pub mod allowlist;
pub mod audit;
pub mod consent;

pub use allowlist::{
    is_credential_material, AllowCheckResult, AllowList, AllowListConfig, CredentialGrant,
    PathOperation,
};
pub use audit::{AuditLoggerSync, AuditRecord, DecisionOutcome};
pub use consent::{
    AutomatedConsentHandler, ChannelConsentBridge, ConsentError, ConsentHandler, ConsentRequest,
    ConsentResponse, PasswordVault, ScopeExpansion, SecretManager,
};

use rullama_permission::policy::{PolicyAction, PolicyEngine, PolicyRequest};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::RwLock;

/// The decision produced by the `FsPermissionGate` for consuming modules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionDecision {
    /// Action is permitted to proceed.
    Granted,
    /// Action is blocked with an explanation.
    Denied { reason: String },
    /// Out-of-scope action is paused awaiting operator consent.
    PendingConsent { request_id: String },
}

impl PermissionDecision {
    pub fn is_granted(&self) -> bool {
        matches!(self, PermissionDecision::Granted)
    }
}

/// Main permission coordinator wrapping the allowlist policy engine,
/// the asynchronous human consent bridge, the synchronous secret manager,
/// and the synchronous audit logger.
pub struct FsPermissionGate {
    allowlist: Arc<RwLock<AllowList>>,
    audit: Arc<AuditLoggerSync>,
    consent_handler: Arc<dyn ConsentHandler>,
    secret_manager: Arc<dyn SecretManager>,
    policy_engine: PolicyEngine,
    config_path: Option<PathBuf>,
}

impl FsPermissionGate {
    /// Create a new `FsPermissionGate`.
    ///
    /// `secret_manager` is the Tier 2 Credential Gate authority. The gate calls it
    /// synchronously itself, so credential enforcement does not depend on which
    /// `ConsentHandler` implementation is supplied.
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

    /// Initialize a `FsPermissionGate` using default configuration and audit file locations.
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
        Ok(Self::new(allowlist, audit, consent_handler, secret_manager, Some(config_path)))
    }

    /// Primary permission evaluation gateway.
    ///
    /// Enforces the two policy tiers defined in `modules/fs-permission-gate.md`:
    ///
    /// 1. **General Consent Gate** — unrestricted out-of-scope paths. Prompts the
    ///    operator for a Yes/No and dynamically expands the allow-list.
    /// 2. **Credential Gate** — paths matching `high_risk_paths` or `denied_paths`.
    ///    Checked FIRST, bypasses general consent, and requires synchronous
    ///    validation against the secret manager.
    pub async fn check_permission(
        &self,
        agent_id: Option<&str>,
        target_path: impl AsRef<Path>,
        op: PathOperation,
    ) -> PermissionDecision {
        let start_time = Instant::now();
        let path = target_path.as_ref();

        // Tier 0 — the absolute floor. Two independent layers, and neither is
        // released by any credential or by any entry in `config/permissions.json`:
        //
        //   a) `rullama_permission::PolicyEngine` keyword rules. BOTH `Deny` and
        //      `DenyWithMessage` are denials. Matching only `Deny` silently
        //      bypasses the engine's "secret in path" rule, because that rule
        //      reports `DenyWithMessage` rather than `Deny`.
        //   b) The credential-material floor, which covers the private-key
        //      extensions the engine does not know about (`*.key`, `*.pem`, ...).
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
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("<unnamed>")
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

        // 1. Allowlist evaluation, including the high-risk / deny-override scan.
        let check_result = {
            let reader = self.allowlist.read().await;
            reader.check_path(path, op)
        };

        match check_result {
            AllowCheckResult::Allowed => {
                let _ = self.audit.record_decision(
                    agent_id,
                    path,
                    op,
                    DecisionOutcome::GrantedAllowed,
                    None,
                    Some(start_time.elapsed().as_millis() as u64),
                );
                PermissionDecision::Granted
            }

            // The only non-promptable outcome. A disabled capability cannot be
            // unlocked by a credential or by operator consent.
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

            AllowCheckResult::HighRisk { matched_pattern, overrode_deny } => {
                // A `denied_paths` match always demands a credential. A
                // `high_risk_paths` match honours the master switch.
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
                    self.handle_consent_flow(agent_id, path, op, &start_time).await
                }
            }

            AllowCheckResult::OutOfScope => {
                self.handle_consent_flow(agent_id, path, op, &start_time).await
            }
        }
    }

    /// Tier 2 — Credential Gate.
    ///
    /// Collects a credential from the operator, then validates it **synchronously**
    /// against the gate's own `SecretManager`. On success the path is unlocked for
    /// the remainder of the session with exact-path scope; the factory config is
    /// never written to.
    async fn handle_credential_gate(
        &self,
        agent_id: Option<&str>,
        path: &Path,
        op: PathOperation,
        matched_pattern: &str,
        overrode_deny: bool,
        start: &Instant,
    ) -> PermissionDecision {
        let request_id = format!("req-{}", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0));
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
                return self.deny_credential(agent_id, path, op, "no credential was presented", start);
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

        // Synchronous, in-gate validation. The handler only collects the
        // credential; this is the single place it is actually checked.
        if !self
            .secret_manager
            .validate_credential(path, response.password_provided.as_deref())
        {
            return self.deny_credential(agent_id, path, op, "the presented credential was rejected", start);
        }

        // Credential grants are session-scoped and exact-path. They deliberately
        // do NOT go through `expand_allowed_path`, so a secret-file unlock can
        // never be widened into a parent-directory glob (module Build Note #2).
        {
            let mut writer = self.allowlist.write().await;
            writer.grant_credential(path);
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

        // Recorded distinctly for non-repudiation when an explicit deny was overridden.
        let outcome = if overrode_deny {
            DecisionOutcome::GrantedCredentialOverride
        } else {
            DecisionOutcome::GrantedUserConsent
        };

        let _ = self.audit.record_decision(agent_id, path, op, outcome, Some(&reason), Some(start.elapsed().as_millis() as u64));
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

    /// Tier 1 — General Consent Gate.
    ///
    /// Prompts the operator Yes/No for unrestricted out-of-scope paths and
    /// expands the allow-list on approval.
    async fn handle_consent_flow(
        &self,
        agent_id: Option<&str>,
        path: &Path,
        op: PathOperation,
        start: &Instant,
    ) -> PermissionDecision {
        // Defence in depth: a `denied_paths` match must NEVER reach the general
        // gate, because that flow would widen it via a parent-directory glob
        // without a credential. (`high_risk_paths` is exempt only when the
        // `require_password_for_high_risk` master switch deliberately downgrades
        // it to general consent.)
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

        let request_id = format!("req-{}", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0));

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
                    self.apply_scope_expansion(path, op, &response).await;

                    let _ = self.audit.record_decision(
                        agent_id,
                        path,
                        op,
                        DecisionOutcome::GrantedUserConsent,
                        response.operator_notes.as_deref(),
                        Some(start.elapsed().as_millis() as u64),
                    );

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
                let reason = "Authentication rejected: invalid high-risk directory password".to_string();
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

    /// Apply the operator's chosen scope expansion to the session allow-list.
    async fn apply_scope_expansion(&self, path: &Path, op: PathOperation, response: &ConsentResponse) {
        let patterns_to_add = scope_patterns_for(path);

        let mut writer = self.allowlist.write().await;
        match response.scope_expansion {
            ScopeExpansion::Once => {
                // One-off operation allowed without expanding any pattern.
            }
            ScopeExpansion::Session => {
                for pat in &patterns_to_add {
                    writer.expand_allowed_path(pat, op);
                }
            }
            ScopeExpansion::Persistent => {
                for pat in &patterns_to_add {
                    writer.expand_allowed_path(pat, op);
                }
                if let Some(ref config_path) = self.config_path {
                    let _ = writer.save_to_file(config_path);
                }
            }
        }
    }

    /// Access the underlying allowlist.
    pub fn allowlist(&self) -> Arc<RwLock<AllowList>> {
        Arc::clone(&self.allowlist)
    }

    /// Access the audit logger.
    pub fn audit(&self) -> Arc<AuditLoggerSync> {
        Arc::clone(&self.audit)
    }

    /// Access the Credential Gate secret manager.
    pub fn secret_manager(&self) -> Arc<dyn SecretManager> {
        Arc::clone(&self.secret_manager)
    }
}

/// Build the patterns a general-consent grant should add to the allow-list.
///
/// BUILD NOTE #2: never append `/**` to a file path. A grant on
/// `/ws/images/logo.png` must add the exact file AND the parent directory glob
/// `/ws/images/**`, never the invalid `/ws/images/logo.png/**` (which matches no
/// sibling file and generates a file-as-directory glob).
fn scope_patterns_for(path: &Path) -> Vec<String> {
    let raw = path.display().to_string();
    let trimmed = raw.trim_end_matches('/');
    let mut patterns = vec![raw.clone()];

    // Self-glob only makes sense for a real directory.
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

    #[test]
    fn test_scope_patterns_include_exact_and_parent() {
        let patterns = scope_patterns_for(Path::new("/workspace/images/logo.png"));
        assert!(patterns.contains(&"/workspace/images/logo.png".to_string()));
        assert!(patterns.contains(&"/workspace/images/**".to_string()));
        // Never the invalid file-as-directory glob.
        assert!(!patterns.contains(&"/workspace/images/logo.png/**".to_string()));
    }

    #[test]
    fn test_scope_patterns_for_root() {
        let patterns = scope_patterns_for(Path::new("/"));
        assert!(patterns.contains(&"/**".to_string()));
        // No empty or duplicate-slash parent entry.
        assert!(!patterns.iter().any(|p| p.is_empty() || p.contains("//")));
    }
}
