pub mod allowlist;
pub mod audit;
pub mod consent;

pub use allowlist::{AllowCheckResult, AllowList, AllowListConfig, PathOperation};
pub use audit::{AuditLoggerSync, AuditRecord, DecisionOutcome};
pub use consent::{
    AutomatedConsentHandler, ChannelConsentBridge, ConsentError, ConsentHandler, ConsentRequest,
    ConsentResponse, ScopeExpansion,
};

use rullama_permission::policy::{PolicyAction, PolicyEngine, PolicyRequest};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::RwLock;

/// The decision produced by the `PermissionGate` for consuming modules.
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
/// the asynchronous human consent bridge, and the synchronous audit logger.
pub struct PermissionGate {
    allowlist: Arc<RwLock<AllowList>>,
    audit: Arc<AuditLoggerSync>,
    consent_handler: Arc<dyn ConsentHandler>,
    policy_engine: PolicyEngine,
    config_path: Option<PathBuf>,
}

impl PermissionGate {
    /// Create a new `PermissionGate`.
    pub fn new(
        allowlist: AllowList,
        audit: Arc<AuditLoggerSync>,
        consent_handler: Arc<dyn ConsentHandler>,
        config_path: Option<PathBuf>,
    ) -> Self {
        let policy_engine = PolicyEngine::with_defaults();
        Self {
            allowlist: Arc::new(RwLock::new(allowlist)),
            audit,
            consent_handler,
            policy_engine,
            config_path,
        }
    }

    /// Initialize a `PermissionGate` using default configuration and audit file locations.
    pub fn from_default_config(consent_handler: Arc<dyn ConsentHandler>) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let config_path = PathBuf::from("config/permissions.json");
        let allowlist = if config_path.exists() {
            AllowList::load_from_file(&config_path)?
        } else {
            AllowList::from_config(AllowListConfig::default())
        };

        let audit = Arc::new(AuditLoggerSync::default_path()?);
        Ok(Self::new(allowlist, audit, consent_handler, Some(config_path)))
    }

    /// Primary permission evaluation gateway.
    ///
    /// Intercepts filesystem operations and returns a `PermissionDecision`.
    /// Handles in-scope approvals, strict deny-overrides, and async consent prompts.
    pub async fn check_permission(
        &self,
        agent_id: Option<&str>,
        target_path: impl AsRef<Path>,
        op: PathOperation,
    ) -> PermissionDecision {
        let start_time = Instant::now();
        let path = target_path.as_ref();

        // 1. Evaluate rullama policy engine
        let req = PolicyRequest::for_file(&path.to_string_lossy(), &op.to_string());
        let engine_decision = self.policy_engine.evaluate(&req);
        if let PolicyAction::Deny = engine_decision.action {
            let reason = engine_decision
                .reason
                .unwrap_or_else(|| "Denied by rullama policy engine rules".to_string());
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

        // 2. Evaluate against allowlist / denylist rules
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
            AllowCheckResult::Denied { reason } => {
                let _ = self.audit.record_decision(
                    agent_id,
                    path,
                    op,
                    DecisionOutcome::DeniedByPolicy,
                    Some(&reason),
                    Some(start_time.elapsed().as_millis() as u64),
                );
                PermissionDecision::Denied { reason }
            }
            AllowCheckResult::OutOfScope { is_high_risk } => {
                // Out of scope -> trigger async consent flow
                self.handle_consent_flow(agent_id, path, op, is_high_risk, start_time)
                    .await
            }
        }
    }

    /// Asynchronous consent bridge execution.
    async fn handle_consent_flow(
        &self,
        agent_id: Option<&str>,
        path: &Path,
        op: PathOperation,
        is_high_risk: bool,
        start_time: Instant,
    ) -> PermissionDecision {
        let request_id = format!("req-{}", chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0));
        let require_password = {
            let reader = self.allowlist.read().await;
            is_high_risk && reader.config().require_password_for_high_risk
        };

        let req = ConsentRequest {
            id: request_id.clone(),
            agent_id: agent_id.map(|s| s.to_string()),
            path: path.to_path_buf(),
            operation: op,
            reason: format!(
                "Agent attempted {} on out-of-scope path '{}'{}",
                op,
                path.display(),
                if is_high_risk { " [HIGH RISK]" } else { "" }
            ),
            is_high_risk,
            requires_password: require_password,
            created_at: chrono::Utc::now(),
        };

        match self.consent_handler.request_consent(req).await {
            Ok(response) => {
                if response.approved {
                    // Expand scope according to operator instructions
                    let mut patterns_to_add = Vec::new();
                    let raw_path = path.display().to_string();
                    patterns_to_add.push(raw_path.clone());
                    patterns_to_add.push(format!("{}/**", raw_path.trim_end_matches('/')));
                    if let Some(parent) = path.parent() {
                        let parent_str = parent.display().to_string();
                        if !parent_str.is_empty() && parent_str != "/" {
                            patterns_to_add.push(format!("{}/**", parent_str.trim_end_matches('/')));
                        }
                    }

                    {
                        let mut writer = self.allowlist.write().await;
                        match response.scope_expansion {
                            ScopeExpansion::Once => {
                                // One-off operation allowed without expanding pattern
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

                    let _ = self.audit.record_decision(
                        agent_id,
                        path,
                        op,
                        DecisionOutcome::GrantedUserConsent,
                        response.operator_notes.as_deref(),
                        Some(start_time.elapsed().as_millis() as u64),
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
                        Some(start_time.elapsed().as_millis() as u64),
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
                    Some(start_time.elapsed().as_millis() as u64),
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
                    Some(start_time.elapsed().as_millis() as u64),
                );
                PermissionDecision::Denied { reason }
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
}
