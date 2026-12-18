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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScopeExpansion {
    Once,
    Session,
    Persistent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsentRequest {
    pub id: String,
    pub agent_id: Option<String>,
    pub path: PathBuf,
    pub operation: PathOperation,
    pub reason: String,
    pub is_high_risk: bool,
    pub requires_password: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsentResponse {
    pub request_id: String,
    pub approved: bool,
    pub scope_expansion: ScopeExpansion,
    pub operator_notes: Option<String>,
    pub password_provided: Option<String>,
}

pub trait SecretManager: Send + Sync {
    fn validate_credential(&self, path: &Path, credential: Option<&str>) -> bool;
}

#[derive(Debug, Clone, Default)]
pub struct PasswordVault {
    default_password: Option<String>,
    path_passwords: HashMap<String, String>,
}

impl PasswordVault {
    pub fn new(default_password: Option<String>) -> Self {
        Self {
            default_password,
            path_passwords: HashMap::new(),
        }
    }

    pub fn with_path_password(
        mut self,
        path_prefix: impl Into<String>,
        password: impl Into<String>,
    ) -> Self {
        let prefix = path_prefix.into().replace('\\', "/");
        self.path_passwords.insert(prefix.trim_end_matches('/').to_string(), password.into());
        self
    }

    pub fn expected_password_for(&self, path: &Path) -> Option<&str> {
        let path_str = path.to_string_lossy().replace('\\', "/");
        let mut best: Option<(&String, &String)> = None;

        for (prefix, expected) in &self.path_passwords {
            let matches = path_str == prefix.as_str()
                || (path_str.starts_with(prefix.as_str())
                    && path_str.as_bytes().get(prefix.len()) == Some(&b'/'));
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
            None => false,
        }
    }
}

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

#[async_trait]
pub trait ConsentHandler: Send + Sync {
    async fn request_consent(&self, req: ConsentRequest) -> Result<ConsentResponse, ConsentError>;

    fn secret_manager(&self) -> Option<Arc<dyn SecretManager>> {
        None
    }
}

pub struct ChannelConsentBridge {
    tx: mpsc::Sender<(ConsentRequest, oneshot::Sender<ConsentResponse>)>,
    secret_manager: Arc<dyn SecretManager>,
    timeout: Duration,
}

impl ChannelConsentBridge {
    pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);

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

pub struct AutomatedConsentHandler {
    auto_approve: bool,
    secret_manager: Arc<dyn SecretManager>,
    presented_credential: Option<String>,
    pending_records: Arc<Mutex<HashMap<String, ConsentRequest>>>,
}

impl AutomatedConsentHandler {
    pub fn new(auto_approve: bool, operator_password: Option<String>) -> Self {
        Self::with_secret_manager(
            auto_approve,
            Arc::new(PasswordVault::new(operator_password.clone())),
            operator_password,
        )
    }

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

    use std::sync::atomic::{AtomicU64, Ordering};

    fn test_credential() -> String {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        format!("cred-{}-{n}", std::process::id())
    }
    
    fn vault_with_passwords(root: &str, vault_pw: &str) -> PasswordVault {
        PasswordVault::new(Some(root.to_string()))
            .with_path_password("/vault/private", vault_pw)
    }

    #[test]
    fn test_valid_and_invalid_credentials() {
        let root = test_credential();
        let vault_pw = test_credential();
        let v = vault_with_passwords(&root, &vault_pw);

        assert!(v.validate_credential(Path::new("/etc/hosts"), Some(&root)));
        assert!(!v.validate_credential(Path::new("/etc/hosts"), Some("nope")));
        assert!(!v.validate_credential(Path::new("/etc/hosts"), None));
        assert!(!v.validate_credential(Path::new("/etc/hosts"), Some("   ")));
    }

    #[test]
    fn test_longest_prefix_wins() {
        let root = test_credential();
        let vault_pw = test_credential();
        let v = vault_with_passwords(&root, &vault_pw);

        assert!(v.validate_credential(Path::new("/vault/private/keys.json"), Some(&vault_pw)));
        assert!(!v.validate_credential(Path::new("/vault/private/keys.json"), Some(&root)));
        assert!(v.validate_credential(Path::new("/vault/other.json"), Some(&root)));
    }

    #[test]
    fn test_prefix_must_respect_path_boundary() {
        let root = test_credential();
        let vault_pw = test_credential();
        let v = vault_with_passwords(&root, &vault_pw);

        assert_eq!(
            v.expected_password_for(Path::new("/vault/private-other/x.json")),
            Some(root.as_str())
        );
    }

    #[test]
    fn test_empty_vault_denies_everything() {
        let v = PasswordVault::new(None);
        assert!(!v.validate_credential(Path::new("/etc/hosts"), Some("anything")));
    }

    #[tokio::test]
    async fn test_automated_handler_presents_credential_at_gate() {
        let cred = test_credential();
        let handler = AutomatedConsentHandler::new(true, Some(cred.clone()));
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
        assert_eq!(resp.password_provided.as_deref(), Some(cred.as_str()));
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
