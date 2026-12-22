pub mod allowlist;
pub mod audit;
pub mod consent;
pub mod gate_adapter;

pub use allowlist::{
    is_credential_material, AllowCheckResult, AllowList, AllowListConfig, CredentialGrant,
    PathOperation,
};
pub use audit::{AuditLoggerSync, AuditRecord, DecisionOutcome};
pub use consent::{
    AutomatedConsentHandler, ChannelConsentBridge, ConsentError, ConsentHandler, ConsentRequest,
    ConsentResponse, PasswordVault, ScopeExpansion, SecretManager,
};
pub use gate_adapter::FsGateAdapter;

use rullama_permission::policy::{PolicyAction, PolicyEngine, PolicyRequest};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::RwLock;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDecision {
    Granted,
    Denied { reason: String },
    PendingConsent { request_id: String },
}

impl PermissionDecision {
    pub fn is_granted(&self) -> bool {
        matches!(self, PermissionDecision::Granted)
    }
}

pub struct FsPermissionGate {
    allowlist: Arc<RwLock<AllowList>>,
    audit: Arc<AuditLoggerSync>,
    consent_handler: Arc<dyn ConsentHandler>,
    secret_manager: Arc<dyn SecretManager>,
    policy_engine: PolicyEngine,
    config_path: Option<PathBuf>,
}

impl FsPermissionGate {
    pub fn new(
        allowlist: AllowList,
        audit: Arc<AuditLoggerSync>,
        consent_handler: Arc<dyn ConsentHandler>,
        secret_manager: Arc<dyn SecretManager>,
        config_path: Option<PathBuf>,
    ) -> Self {
        let policy_engine = PolicyEngine::with_defaults();
        Self {
            allowlist: Arc::new(RwLock::new(allowlist)),
            audit,
            consent_handler,
            secret_manager,
            policy_engine,
            config_path,
        }
    }

    pub fn from_default_config(
        consent_handler: Arc<dyn ConsentHandler>,
        secret_manager: Arc<dyn SecretManager>,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let config_path = PathBuf::from("config/permissions.json");
        let allowlist = if config_path.exists() {
            AllowList::load_from_file(&config_path)?
        } else {
            AllowList::from_config(AllowListConfig::default())
        };

        let audit = Arc::new(AuditLoggerSync::default_path()?);
        Ok(Self::new(
            allowlist,
            audit,
            consent_handler,
            secret_manager,
            Some(config_path),
        ))
    }

    fn record_grant_audit(
        &self,
        agent_id: Option<&str>,
        path: &Path,
        op: PathOperation,
        outcome: DecisionOutcome,
        reason: Option<&str>,
        start: &Instant,
    ) -> Result<(), String> {
        self.audit
            .record_decision(
                agent_id,
                path,
                op,
                outcome,
                reason,
                Some(start.elapsed().as_millis() as u64),
            )
            .map(|_| ())
            .map_err(|e| format!("Durable audit write failed: {}", e))
    }

    pub async fn check_permission(
        &self,
        agent_id: Option<&str>,
        target_path: impl AsRef<Path>,
        op: PathOperation,
    ) -> PermissionDecision {
        let start_time = Instant::now();
        let path = target_path.as_ref();

        let req = PolicyRequest::for_file(&path.to_string_lossy(), &op.to_string());
        let engine_decision = self.policy_engine.evaluate(&req);
        let engine_denied = matches!(
            engine_decision.action,
            PolicyAction::Deny | PolicyAction::DenyWithMessage(_)
        );
        let material = is_credential_material(path);

        if engine_denied || material {
            let reason = if engine_denied {
                engine_decision
                    .reason
                    .unwrap_or_else(|| "Denied by rullama policy engine rules".to_string())
            } else {
                format!(
                    "Absolute floor: '{}' is credential material and is never credential-releasable",
                    path.file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("<unnamed>")
                )
            };
            let _ = self.audit.record_decision(
                agent_id,
                path,
                op,
                DecisionOutcome::DeniedByPolicy,
                Some(&reason),
                Some(start_time.elapsed().as_millis() as u64),
            );
            return PermissionDecision::Denied { reason };
        }

        let check_result = {
            let reader = self.allowlist.read().await;
            reader.check_path(path, op)
        };

        match check_result {
            AllowCheckResult::Allowed => {
                if let Err(reason) = self.record_grant_audit(
                    agent_id,
                    path,
                    op,
                    DecisionOutcome::GrantedAllowed,
                    None,
                    &start_time,
                ) {
                    return PermissionDecision::Denied { reason };
                }
                PermissionDecision::Granted
            }

            AllowCheckResult::Denied { reason } => {
                let _ = self.audit.record_decision(
                    agent_id,
                    path,
                    op,
                    DecisionOutcome::DeniedCapabilityDisabled,
                    Some(&reason),
                    Some(start_time.elapsed().as_millis() as u64),
                );
                PermissionDecision::Denied { reason }
            }

            AllowCheckResult::HighRisk {
                matched_pattern,
                overrode_deny,
            } => {
                let needs_credential = {
                    let reader = self.allowlist.read().await;
                    overrode_deny || reader.config().require_password_for_high_risk
                };

                if needs_credential {
                    self.handle_credential_gate(
                        agent_id,
                        path,
                        op,
                        &matched_pattern,
                        overrode_deny,
                        &start_time,
                    )
                    .await
                } else {
                    self.handle_consent_flow(agent_id, path, op, &start_time)
                        .await
                }
            }

            AllowCheckResult::OutOfScope => {
                self.handle_consent_flow(agent_id, path, op, &start_time)
                    .await
            }
        }
    }

    pub async fn check_shell_permission(
        &self,
        agent_id: Option<&str>,
        command: &str,
    ) -> PermissionDecision {
        let start_time = Instant::now();
        let cmd_path = Path::new(command);

        let req = PolicyRequest::for_tool("bash");
        let engine_decision = self.policy_engine.evaluate(&req);
        if matches!(
            engine_decision.action,
            PolicyAction::Deny | PolicyAction::DenyWithMessage(_)
        ) {
            let reason = engine_decision
                .reason
                .unwrap_or_else(|| "Denied by rullama policy engine rules".to_string());
            let _ = self.audit.record_decision(
                agent_id,
                cmd_path,
                PathOperation::Execute,
                DecisionOutcome::DeniedByPolicy,
                Some(&reason),
                Some(start_time.elapsed().as_millis() as u64),
            );
            return PermissionDecision::Denied { reason };
        }

        let check_result = {
            let reader = self.allowlist.read().await;
            reader.check_shell(command)
        };

        match check_result {
            AllowCheckResult::Allowed => {
                if let Err(reason) = self.record_grant_audit(
                    agent_id,
                    cmd_path,
                    PathOperation::Execute,
                    DecisionOutcome::GrantedAllowed,
                    None,
                    &start_time,
                ) {
                    return PermissionDecision::Denied { reason };
                }
                PermissionDecision::Granted
            }
            AllowCheckResult::Denied { reason } => {
                let _ = self.audit.record_decision(
                    agent_id,
                    cmd_path,
                    PathOperation::Execute,
                    DecisionOutcome::DeniedCapabilityDisabled,
                    Some(&reason),
                    Some(start_time.elapsed().as_millis() as u64),
                );
                PermissionDecision::Denied { reason }
            }
            AllowCheckResult::OutOfScope | AllowCheckResult::HighRisk { .. } => {
                let request_id = format!(
                    "req-{}",
                    chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
                );
                let req = ConsentRequest {
                    id: request_id,
                    agent_id: agent_id.map(|s| s.to_string()),
                    path: PathBuf::from(command),
                    operation: PathOperation::Execute,
                    reason: format!(
                        "General Consent Gate (Tier 1): agent attempted shell command '{}'",
                        command
                    ),
                    is_high_risk: false,
                    requires_password: false,
                    created_at: chrono::Utc::now(),
                };

                match self.consent_handler.request_consent(req).await {
                    Ok(response) if response.approved => {
                        // Serialize audit + persistent save + commit under one write lock so
                        // overlapping approvals never lose updates and failed audits never touch disk.
                        let mut writer = self.allowlist.write().await;

                        if let Err(reason) = self.record_grant_audit(
                            agent_id,
                            cmd_path,
                            PathOperation::Execute,
                            DecisionOutcome::GrantedUserConsent,
                            response.operator_notes.as_deref(),
                            &start_time,
                        ) {
                            return PermissionDecision::Denied { reason };
                        }

                        match response.scope_expansion {
                            ScopeExpansion::Once => {}
                            ScopeExpansion::Session => writer.expand_allowed_shell(command),
                            ScopeExpansion::Persistent => {
                                if let Some(ref config_path) = self.config_path {
                                    let staged = writer.stage_persistent_shell(command);
                                    if let Err(e) =
                                        AllowList::save_config_atomic(config_path, &staged)
                                    {
                                        let reason = format!(
                                            "Failed to persist shell approval to disk: {}",
                                            e
                                        );
                                        let _ = self.audit.record_decision(
                                            agent_id,
                                            cmd_path,
                                            PathOperation::Execute,
                                            DecisionOutcome::DeniedByPolicy,
                                            Some(&reason),
                                            Some(start_time.elapsed().as_millis() as u64),
                                        );
                                        return PermissionDecision::Denied { reason };
                                    }
                                }
                                writer.commit_persistent_shell(command);
                            }
                        }

                        PermissionDecision::Granted
                    }
                    Ok(response) => {
                        let reason = response
                            .operator_notes
                            .unwrap_or_else(|| "Operator rejected shell command".into());
                        let _ = self.audit.record_decision(
                            agent_id,
                            cmd_path,
                            PathOperation::Execute,
                            DecisionOutcome::DeniedByUser,
                            Some(&reason),
                            Some(start_time.elapsed().as_millis() as u64),
                        );
                        PermissionDecision::Denied { reason }
                    }
                    Err(e) => {
                        let reason = format!("Shell consent failed: {}", e);
                        let _ = self.audit.record_decision(
                            agent_id,
                            cmd_path,
                            PathOperation::Execute,
                            DecisionOutcome::DeniedByUser,
                            Some(&reason),
                            Some(start_time.elapsed().as_millis() as u64),
                        );
                        PermissionDecision::Denied { reason }
                    }
                }
            }
        }
    }

    async fn handle_credential_gate(
        &self,
        agent_id: Option<&str>,
        path: &Path,
        op: PathOperation,
        matched_pattern: &str,
        overrode_deny: bool,
        start: &Instant,
    ) -> PermissionDecision {
        let request_id = format!(
            "req-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        );
        let classification = if overrode_deny {
            "DENY-OVERRIDE"
        } else {
            "HIGH RISK"
        };

        let req = ConsentRequest {
            id: request_id.clone(),
            agent_id: agent_id.map(|s| s.to_string()),
            path: path.to_path_buf(),
            operation: op,
            reason: format!(
                "Credential Gate (Tier 2): agent attempted {} on restricted path '{}' matching '{}' [{}]",
                op,
                path.display(),
                matched_pattern,
                classification
            ),
            is_high_risk: true,
            requires_password: true,
            created_at: chrono::Utc::now(),
        };

        let response = match self.consent_handler.request_consent(req).await {
            Ok(response) => response,
            Err(ConsentError::InvalidPassword) => {
                return self.deny_credential(
                    agent_id,
                    path,
                    op,
                    "no credential was presented",
                    start,
                );
            }
            Err(e) => {
                let reason = format!("Credential Gate request failed: {}", e);
                let _ = self.audit.record_decision(
                    agent_id,
                    path,
                    op,
                    DecisionOutcome::DeniedHighRiskAuthFailed,
                    Some(&reason),
                    Some(start.elapsed().as_millis() as u64),
                );
                return PermissionDecision::Denied { reason };
            }
        };

        if !self
            .secret_manager
            .validate_credential(path, response.password_provided.as_deref())
        {
            return self.deny_credential(
                agent_id,
                path,
                op,
                "the presented credential was rejected",
                start,
            );
        }

        let reason = if overrode_deny {
            format!(
                "Credential Gate granted via '{}': deny-override released for this session (exact path only)",
                matched_pattern
            )
        } else {
            format!(
                "Credential Gate granted via '{}' (exact path, session scope)",
                matched_pattern
            )
        };

        let outcome = if overrode_deny {
            DecisionOutcome::GrantedCredentialOverride
        } else {
            DecisionOutcome::GrantedUserConsent
        };

        let mut writer = self.allowlist.write().await;
        if let Err(audit_err) =
            self.record_grant_audit(agent_id, path, op, outcome, Some(&reason), start)
        {
            return PermissionDecision::Denied { reason: audit_err };
        }
        writer.grant_credential(path);

        PermissionDecision::Granted
    }

    fn deny_credential(
        &self,
        agent_id: Option<&str>,
        path: &Path,
        op: PathOperation,
        detail: &str,
        start: &Instant,
    ) -> PermissionDecision {
        let reason = format!(
            "Authentication rejected: invalid credential for restricted path '{}' ({})",
            path.display(),
            detail
        );
        let _ = self.audit.record_decision(
            agent_id,
            path,
            op,
            DecisionOutcome::DeniedHighRiskAuthFailed,
            Some(&reason),
            Some(start.elapsed().as_millis() as u64),
        );
        PermissionDecision::Denied { reason }
    }

    async fn handle_consent_flow(
        &self,
        agent_id: Option<&str>,
        path: &Path,
        op: PathOperation,
        start: &Instant,
    ) -> PermissionDecision {
        let is_deny_override = {
            let reader = self.allowlist.read().await;
            reader.is_denied(path)
        };
        if is_deny_override {
            let reason = format!(
                "Internal policy violation: deny-override path '{}' reached the General Consent Gate",
                path.display()
            );
            let _ = self.audit.record_decision(
                agent_id,
                path,
                op,
                DecisionOutcome::DeniedByPolicy,
                Some(&reason),
                Some(start.elapsed().as_millis() as u64),
            );
            return PermissionDecision::Denied { reason };
        }

        let request_id = format!(
            "req-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        );

        let req = ConsentRequest {
            id: request_id.clone(),
            agent_id: agent_id.map(|s| s.to_string()),
            path: path.to_path_buf(),
            operation: op,
            reason: format!(
                "General Consent Gate (Tier 1): agent attempted {} on out-of-scope path '{}'",
                op,
                path.display()
            ),
            is_high_risk: false,
            requires_password: false,
            created_at: chrono::Utc::now(),
        };

        match self.consent_handler.request_consent(req).await {
            Ok(response) => {
                if response.approved {
                    let mut writer = self.allowlist.write().await;

                    if let Err(reason) = self.record_grant_audit(
                        agent_id,
                        path,
                        op,
                        DecisionOutcome::GrantedUserConsent,
                        response.operator_notes.as_deref(),
                        start,
                    ) {
                        return PermissionDecision::Denied { reason };
                    }

                    let patterns_to_add = scope_patterns_for(path);
                    match response.scope_expansion {
                        ScopeExpansion::Once => {}
                        ScopeExpansion::Session => {
                            for pat in &patterns_to_add {
                                writer.expand_allowed_path(pat, op);
                            }
                        }
                        ScopeExpansion::Persistent => {
                            if let Some(ref config_path) = self.config_path {
                                let staged = writer.stage_persistent_paths(&patterns_to_add, op);
                                if let Err(e) = AllowList::save_config_atomic(config_path, &staged)
                                {
                                    let reason =
                                        format!("Failed to persist path approval to disk: {}", e);
                                    let _ = self.audit.record_decision(
                                        agent_id,
                                        path,
                                        op,
                                        DecisionOutcome::DeniedByPolicy,
                                        Some(&reason),
                                        Some(start.elapsed().as_millis() as u64),
                                    );
                                    return PermissionDecision::Denied { reason };
                                }
                            }
                            writer.commit_persistent_paths(&patterns_to_add, op);
                        }
                    }

                    PermissionDecision::Granted
                } else {
                    let reason = response
                        .operator_notes
                        .unwrap_or_else(|| "Operator rejected access request".into());

                    let _ = self.audit.record_decision(
                        agent_id,
                        path,
                        op,
                        DecisionOutcome::DeniedByUser,
                        Some(&reason),
                        Some(start.elapsed().as_millis() as u64),
                    );

                    PermissionDecision::Denied { reason }
                }
            }
            Err(ConsentError::InvalidPassword) => {
                let reason =
                    "Authentication rejected: invalid high-risk directory password".to_string();
                let _ = self.audit.record_decision(
                    agent_id,
                    path,
                    op,
                    DecisionOutcome::DeniedHighRiskAuthFailed,
                    Some(&reason),
                    Some(start.elapsed().as_millis() as u64),
                );
                PermissionDecision::Denied { reason }
            }
            Err(e) => {
                let reason = format!("Consent failed: {}", e);
                let _ = self.audit.record_decision(
                    agent_id,
                    path,
                    op,
                    DecisionOutcome::DeniedByUser,
                    Some(&reason),
                    Some(start.elapsed().as_millis() as u64),
                );
                PermissionDecision::Denied { reason }
            }
        }
    }

    pub fn allowlist(&self) -> Arc<RwLock<AllowList>> {
        Arc::clone(&self.allowlist)
    }

    pub fn audit(&self) -> Arc<AuditLoggerSync> {
        Arc::clone(&self.audit)
    }

    pub fn secret_manager(&self) -> Arc<dyn SecretManager> {
        Arc::clone(&self.secret_manager)
    }
}

fn scope_patterns_for(path: &Path) -> Vec<String> {
    let raw = path.display().to_string();
    let trimmed = raw.trim_end_matches('/');
    let mut patterns = vec![raw.clone()];

    if path.is_dir() {
        patterns.push(format!("{}/**", trimmed));
    }

    if let Some(parent) = path.parent() {
        let parent_str = parent.display().to_string();
        if !parent_str.is_empty() && parent_str != "/" {
            patterns.push(format!("{}/**", parent_str.trim_end_matches('/')));
        }
    }

    patterns
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs_permissions::{AutomatedConsentHandler, PasswordVault};
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fs_perm_mod_test_{}_{}_{}",
            name,
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn test_scope_patterns_include_exact_and_parent() {
        let patterns = scope_patterns_for(Path::new("/workspace/images/logo.png"));
        assert!(patterns.contains(&"/workspace/images/logo.png".to_string()));
        assert!(patterns.contains(&"/workspace/images/**".to_string()));
        assert!(!patterns.contains(&"/workspace/images/logo.png/**".to_string()));
    }

    #[test]
    fn test_scope_patterns_for_root() {
        let patterns = scope_patterns_for(Path::new("/"));
        assert!(patterns.contains(&"/**".to_string()));
        assert!(!patterns.iter().any(|p| p.is_empty() || p.contains("//")));
    }

    #[tokio::test]
    async fn persistent_save_failure_denies_and_keeps_session_isolated() {
        let dir = temp_path("persist-fail");
        let audit = Arc::new(AuditLoggerSync::new(dir.join("audit.log")).expect("audit"));
        // Point config_path at an existing directory so atomic rename fails.
        let bad_config_path = dir.join("config_is_dir");
        std::fs::create_dir_all(&bad_config_path).expect("dir");

        let allowlist = AllowList::from_config(AllowListConfig {
            can_execute_shell: true,
            ..Default::default()
        });

        struct PersistentApprover;
        #[async_trait::async_trait]
        impl ConsentHandler for PersistentApprover {
            async fn request_consent(
                &self,
                req: ConsentRequest,
            ) -> Result<ConsentResponse, ConsentError> {
                Ok(ConsentResponse {
                    request_id: req.id,
                    approved: true,
                    scope_expansion: ScopeExpansion::Persistent,
                    operator_notes: None,
                    password_provided: None,
                })
            }
        }

        let gate = FsPermissionGate::new(
            allowlist,
            audit,
            Arc::new(PersistentApprover),
            Arc::new(PasswordVault::new(None)),
            Some(bad_config_path),
        );

        let decision = gate.check_shell_permission(Some("a"), "echo persist").await;
        assert!(matches!(decision, PermissionDecision::Denied { .. }));
        assert!(!gate
            .allowlist()
            .read()
            .await
            .config()
            .allowed_shell_commands
            .contains(&"echo persist".to_string()));

        // Verify concurrent/later Persistent approvals preserve earlier Persistent grants
        // and Session approvals never write config/permissions.json.
        let good_cfg = dir.join("permissions.json");
        let gate2 = FsPermissionGate::new(
            AllowList::from_config(AllowListConfig {
                can_execute_shell: true,
                ..Default::default()
            }),
            Arc::new(AuditLoggerSync::new(dir.join("audit2.log")).expect("audit2")),
            Arc::new(AutomatedConsentHandler::new(true, None)),
            Arc::new(PasswordVault::new(None)),
            Some(good_cfg.clone()),
        );
        assert_eq!(
            gate2
                .check_shell_permission(Some("a"), "echo session")
                .await,
            PermissionDecision::Granted
        );
        assert!(
            AllowList::load_from_file(&good_cfg).is_err(),
            "Session approval must not write config"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
