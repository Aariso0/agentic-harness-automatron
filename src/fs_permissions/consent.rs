use super::allowlist::PathOperation;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;
use tokio::sync::{mpsc, oneshot, Mutex};

#[derive(Error, Debug)]
pub enum ConsentError {
    #[error("Consent request was cancelled or timed out")]
    TimeoutOrCancelled,
    #[error("Consent channel error: {0}")]
    ChannelError(String),
    #[error("Authentication failed: invalid credential for restricted path")]
    InvalidPassword,
    #[error("Operator rejected access: {0}")]
    Rejected(String),
}

/// Scope expansion duration granted by operator consent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScopeExpansion {
    /// Allow only this single operation execution.
    Once,
    /// Allow this path pattern for the remainder of this session.
    Session,
    /// Persist the path pattern permanently into config/permissions.json.
    Persistent,
}

/// Request dispatched when an agent attempts an out-of-scope or restricted operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsentRequest {
    pub id: String,
    pub agent_id: Option<String>,
    pub path: PathBuf,
    pub operation: PathOperation,
    pub reason: String,
    /// `true` when the path matched `denied_paths` or `high_risk_paths` and this
    /// request is a Tier 2 Credential Gate challenge.
    pub is_high_risk: bool,
    /// `true` when a valid credential must accompany the approval.
    pub requires_password: bool,
    pub created_at: DateTime<Utc>,
}

/// Response received from operator / status UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsentResponse {
    pub request_id: String,
    pub approved: bool,
    pub scope_expansion: ScopeExpansion,
    pub operator_notes: Option<String>,
    /// The credential presented by the operator. Validated by `FsPermissionGate`
    /// against the `SecretManager`; handlers never validate it themselves.
    pub password_provided: Option<String>,
}

/// Synchronous validation against a secret manager or password vault.
///
/// This is the Tier 2 (Credential Gate) authority. `FsPermissionGate` holds an
/// `Arc<dyn SecretManager>` and calls this directly, so credential enforcement
/// is a single point of truth regardless of which `ConsentHandler` is plugged in.
pub trait SecretManager: Send + Sync {
    /// Synchronously validate the credential presented for `path`.
    fn validate_credential(&self, path: &Path, credential: Option<&str>) -> bool;
}

/// Concrete `SecretManager` backed by a configurable in-memory password vault.
///
/// The most specific matching path prefix wins; the default password is the
/// fallback when no prefix rule matches.
#[derive(Debug, Clone, Default)]
pub struct PasswordVault {
    default_password: Option<String>,
    path_passwords: HashMap<String, String>,
}

impl PasswordVault {
    /// Create a vault with an optional fallback password.
    pub fn new(default_password: Option<String>) -> Self {
        Self {
            default_password,
            path_passwords: HashMap::new(),
        }
    }

    /// Require a specific password for paths under `path_prefix`.
    ///
    /// The longest matching prefix wins, so broad rules can be narrowed.
    pub fn with_path_password(
        mut self,
        path_prefix: impl Into<String>,
        password: impl Into<String>,
    ) -> Self {
        let prefix = path_prefix.into().replace('\\', "/");
        self.path_passwords.insert(prefix.trim_end_matches('/').to_string(), password.into());
        self
    }

    /// The password expected for `path`, if any.
    pub fn expected_password_for(&self, path: &Path) -> Option<&str> {
        let path_str = path.to_string_lossy().replace('\\', "/");
        let mut best: Option<(&String, &String)> = None;

        for (prefix, expected) in &self.path_passwords {
            let matches = path_str == prefix.as_str()
                || (path_str.starts_with(prefix.as_str())
                    && path_str.as_bytes().get(prefix.len()) == Some(&b'/'));
            // Longest prefix wins, so a narrow rule can override a broad one.
            let is_better = match &best {
                None => true,
                Some((best_prefix, _)) => prefix.len() > best_prefix.len(),
            };
            if matches && is_better {
                best = Some((prefix, expected));
            }
        }

        match best {
            Some((_, expected)) => Some(expected.as_str()),
            None => self.default_password.as_deref(),
        }
    }
}

impl SecretManager for PasswordVault {
    fn validate_credential(&self, path: &Path, credential: Option<&str>) -> bool {
        let provided = match credential {
            Some(c) if !c.trim().is_empty() => c,
            _ => return false,
        };

        match self.expected_password_for(path) {
            Some(expected) => constant_time_eq(provided, expected),
            // No credential is configured for this path: nothing to validate
            // against, so the Credential Gate cannot be satisfied.
            None => false,
        }
    }
}

/// Length-independent-time string comparison for credential checks.
fn constant_time_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

/// Trait for handling async user consent flows.
///
/// BUILD NOTE: methods MUST use `#[async_trait]`. A native `async fn` here
/// produces a non-dyn-compatible trait (`E0038`) and breaks `Arc<dyn ConsentHandler>`.
#[async_trait]
pub trait ConsentHandler: Send + Sync {
    /// Request consent from the operator.
    /// Execution of the requesting task pauses until this future completes.
    ///
    /// This method only COLLECTS the operator's answer, including any presented
    /// credential. It must NOT validate the credential — `FsPermissionGate` does
    /// that synchronously against the `SecretManager`.
    async fn request_consent(&self, req: ConsentRequest) -> Result<ConsentResponse, ConsentError>;

    /// The secret manager backing this handler, if any.
    ///
    /// Informational only. The gate uses its own `SecretManager` for enforcement.
    fn secret_manager(&self) -> Option<Arc<dyn SecretManager>> {
        None
    }
}

/// Asynchronous channel-based consent bridge.
///
/// Sends `ConsentRequest` through a channel to the UI / operator controller,
/// and awaits a oneshot response.
pub struct ChannelConsentBridge {
    tx: mpsc::Sender<(ConsentRequest, oneshot::Sender<ConsentResponse>)>,
    secret_manager: Arc<dyn SecretManager>,
    timeout: Duration,
}

impl ChannelConsentBridge {
    /// How long to wait for the operator before yielding `TimeoutOrCancelled`.
    pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);

    /// Create a bridge backed by a `PasswordVault` holding `expected_password`.
    pub fn new(
        tx: mpsc::Sender<(ConsentRequest, oneshot::Sender<ConsentResponse>)>,
        expected_password: Option<String>,
    ) -> Self {
        Self {
            tx,
            secret_manager: Arc::new(PasswordVault::new(expected_password)),
            timeout: Self::DEFAULT_TIMEOUT,
        }
    }

    /// Create a bridge with an explicit secret manager and response timeout.
    pub fn with_secret_manager(
        tx: mpsc::Sender<(ConsentRequest, oneshot::Sender<ConsentResponse>)>,
        secret_manager: Arc<dyn SecretManager>,
        timeout: Duration,
    ) -> Self {
        Self {
            tx,
            secret_manager,
            timeout,
        }
    }
}

#[async_trait]
impl ConsentHandler for ChannelConsentBridge {
    async fn request_consent(&self, req: ConsentRequest) -> Result<ConsentResponse, ConsentError> {
        let (resp_tx, resp_rx) = oneshot::channel();

        self.tx
            .send((req.clone(), resp_tx))
            .await
            .map_err(|e| ConsentError::ChannelError(e.to_string()))?;

        // `TimeoutOrCancelled` covers both: the operator never answers, or the
        // UI controller drops the responder.
        let response = tokio::time::timeout(self.timeout, resp_rx)
            .await
            .map_err(|_| ConsentError::TimeoutOrCancelled)?
            .map_err(|_| ConsentError::TimeoutOrCancelled)?;

        if !response.approved {
            return Err(ConsentError::Rejected(
                response
                    .operator_notes
                    .unwrap_or_else(|| "User denied consent".into()),
            ));
        }

        Ok(response)
    }

    fn secret_manager(&self) -> Option<Arc<dyn SecretManager>> {
        Some(Arc::clone(&self.secret_manager))
    }
}

/// Non-interactive consent handler for tests and automated pipelines.
pub struct AutomatedConsentHandler {
    auto_approve: bool,
    secret_manager: Arc<dyn SecretManager>,
    /// Credential this handler automatically presents at the Credential Gate.
    presented_credential: Option<String>,
    pending_records: Arc<Mutex<HashMap<String, ConsentRequest>>>,
}

impl AutomatedConsentHandler {
    /// Create a handler that auto-approves and presents `operator_password`.
    pub fn new(auto_approve: bool, operator_password: Option<String>) -> Self {
        Self::with_secret_manager(
            auto_approve,
            Arc::new(PasswordVault::new(operator_password.clone())),
            operator_password,
        )
    }

    /// Create a handler with an explicit secret manager and presented credential.
    pub fn with_secret_manager(
        auto_approve: bool,
        secret_manager: Arc<dyn SecretManager>,
        presented_credential: Option<String>,
    ) -> Self {
        Self {
            auto_approve,
            secret_manager,
            presented_credential,
            pending_records: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// The most recent consent request this handler observed.
    pub async fn get_last_request(&self) -> Option<ConsentRequest> {
        let lock = self.pending_records.lock().await;
        lock.values().last().cloned()
    }
}

#[async_trait]
impl ConsentHandler for AutomatedConsentHandler {
    async fn request_consent(&self, req: ConsentRequest) -> Result<ConsentResponse, ConsentError> {
        let req_id = req.id.clone();
        {
            let mut lock = self.pending_records.lock().await;
            lock.insert(req_id.clone(), req.clone());
        }

        if !self.auto_approve {
            return Err(ConsentError::Rejected("Automated reject policy".into()));
        }

        let credential_gate = req.requires_password;
        if credential_gate && self.presented_credential.is_none() {
            return Err(ConsentError::InvalidPassword);
        }

        Ok(ConsentResponse {
            request_id: req_id,
            approved: true,
            // Scope for a credential grant is decided by the gate itself
            // (session-scoped, exact path), so the handler's choice is advisory.
            scope_expansion: ScopeExpansion::Session,
            operator_notes: Some(
                if credential_gate {
                    "Auto-approved: credential presented for Credential Gate validation".into()
                } else {
                    "Auto-approved by policy handler".into()
                },
            ),
            password_provided: if credential_gate {
                self.presented_credential.clone()
            } else {
                None
            },
        })
    }

    fn secret_manager(&self) -> Option<Arc<dyn SecretManager>> {
        Some(Arc::clone(&self.secret_manager))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault() -> PasswordVault {
        PasswordVault::new(Some("root-pw".into()))
            .with_path_password("/vault/private", "vault-pw")
    }

    #[test]
    fn test_valid_and_invalid_credentials() {
        let v = vault();
        assert!(v.validate_credential(Path::new("/etc/hosts"), Some("root-pw")));
        assert!(!v.validate_credential(Path::new("/etc/hosts"), Some("nope")));
        assert!(!v.validate_credential(Path::new("/etc/hosts"), None));
        assert!(!v.validate_credential(Path::new("/etc/hosts"), Some("   ")));
    }

    #[test]
    fn test_longest_prefix_wins() {
        let v = vault();
        // The narrower rule beats the default.
        assert!(v.validate_credential(Path::new("/vault/private/keys.json"), Some("vault-pw")));
        assert!(!v.validate_credential(Path::new("/vault/private/keys.json"), Some("root-pw")));
        // A sibling falls through to the default.
        assert!(v.validate_credential(Path::new("/vault/other.json"), Some("root-pw")));
    }

    #[test]
    fn test_prefix_must_respect_path_boundary() {
        let v = vault();
        // "/vault/private-other" must not match the "/vault/private" rule.
        assert_eq!(
            v.expected_password_for(Path::new("/vault/private-other/x.json")),
            Some("root-pw")
        );
    }

    #[test]
    fn test_empty_vault_denies_everything() {
        let v = PasswordVault::new(None);
        assert!(!v.validate_credential(Path::new("/etc/hosts"), Some("anything")));
    }

    #[tokio::test]
    async fn test_automated_handler_presents_credential_at_gate() {
        let handler = AutomatedConsentHandler::new(true, Some("root-pw".into()));
        let req = ConsentRequest {
            id: "req-1".into(),
            agent_id: None,
            path: PathBuf::from("/etc/hosts"),
            operation: PathOperation::Read,
            reason: "test".into(),
            is_high_risk: true,
            requires_password: true,
            created_at: Utc::now(),
        };

        let resp = handler.request_consent(req).await.unwrap();
        assert!(resp.approved);
        assert_eq!(resp.password_provided.as_deref(), Some("root-pw"));
    }

    #[tokio::test]
    async fn test_automated_handler_without_credential_fails_gate() {
        let handler = AutomatedConsentHandler::new(true, None);
        let req = ConsentRequest {
            id: "req-1".into(),
            agent_id: None,
            path: PathBuf::from("/etc/hosts"),
            operation: PathOperation::Read,
            reason: "test".into(),
            is_high_risk: true,
            requires_password: true,
            created_at: Utc::now(),
        };

        assert!(matches!(
            handler.request_consent(req).await,
            Err(ConsentError::InvalidPassword)
        ));
    }
}
