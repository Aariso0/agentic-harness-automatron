use super::allowlist::PathOperation;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use async_trait::async_trait;
use thiserror::Error;
use tokio::sync::{mpsc, oneshot, Mutex};

#[derive(Error, Debug)]
pub enum ConsentError {
    #[error("Consent request was cancelled or timed out")]
    TimeoutOrCancelled,
    #[error("Consent channel error: {0}")]
    ChannelError(String),
    #[error("Authentication failed: invalid password for high-risk path")]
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

/// Request dispatched when an agent attempts an out-of-scope filesystem operation.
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

/// Response received from operator / status UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConsentResponse {
    pub request_id: String,
    pub approved: bool,
    pub scope_expansion: ScopeExpansion,
    pub operator_notes: Option<String>,
    pub password_provided: Option<String>,
}

/// Trait for handling async user consent flows.
#[async_trait]
pub trait ConsentHandler: Send + Sync {
    /// Request consent from the operator.
    /// Execution of the requesting task pauses until this future completes.
    async fn request_consent(&self, req: ConsentRequest) -> Result<ConsentResponse, ConsentError>;

    /// Optional hook to verify password for high-risk path operations.
    fn verify_password(&self, _path: &std::path::Path, password: Option<&str>) -> bool {
        // Default hook accepts configured pass if set, or true if not configured.
        if let Some(pwd) = password {
            !pwd.trim().is_empty()
        } else {
            false
        }
    }
}

/// Asynchronous channel-based consent bridge.
///
/// Sends `ConsentRequest` through a channel to the UI / operator controller,
/// and awaits a oneshot response.
pub struct ChannelConsentBridge {
    tx: mpsc::Sender<(ConsentRequest, oneshot::Sender<ConsentResponse>)>,
    expected_password: Option<String>,
}

impl ChannelConsentBridge {
    pub fn new(
        tx: mpsc::Sender<(ConsentRequest, oneshot::Sender<ConsentResponse>)>,
        expected_password: Option<String>,
    ) -> Self {
        Self {
            tx,
            expected_password,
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

        let response = resp_rx
            .await
            .map_err(|_| ConsentError::TimeoutOrCancelled)?;

        if response.approved && req.requires_password {
            let pwd_ok = self.verify_password(&req.path, response.password_provided.as_deref());
            if !pwd_ok {
                return Err(ConsentError::InvalidPassword);
            }
        }

        if !response.approved {
            return Err(ConsentError::Rejected(
                response
                    .operator_notes
                    .unwrap_or_else(|| "User denied consent".into()),
            ));
        }

        Ok(response)
    }

    fn verify_password(&self, _path: &std::path::Path, password: Option<&str>) -> bool {
        match (&self.expected_password, password) {
            (Some(expected), Some(provided)) => expected == provided,
            (None, _) => true,
            (Some(_), None) => false,
        }
    }
}

/// Mock / Automated consent handler for tests or automated pipelines.
pub struct AutomatedConsentHandler {
    auto_approve: bool,
    expected_password: Option<String>,
    pending_records: Arc<Mutex<HashMap<String, ConsentRequest>>>,
}

impl AutomatedConsentHandler {
    pub fn new(auto_approve: bool, expected_password: Option<String>) -> Self {
        Self {
            auto_approve,
            expected_password,
            pending_records: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn get_last_request(&self) -> Option<ConsentRequest> {
        let lock = self.pending_records.lock().await;
        lock.values().cloned().last()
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

        if req.requires_password {
            if let Some(ref expected) = self.expected_password {
                // If automated, provide expected password
                return Ok(ConsentResponse {
                    request_id: req_id,
                    approved: true,
                    scope_expansion: ScopeExpansion::Session,
                    operator_notes: Some("Auto-approved with valid credential".into()),
                    password_provided: Some(expected.clone()),
                });
            } else {
                return Err(ConsentError::InvalidPassword);
            }
        }

        Ok(ConsentResponse {
            request_id: req_id,
            approved: true,
            scope_expansion: ScopeExpansion::Session,
            operator_notes: Some("Auto-approved by policy handler".into()),
            password_provided: None,
        })
    }

    fn verify_password(&self, _path: &std::path::Path, password: Option<&str>) -> bool {
        match (&self.expected_password, password) {
            (Some(expected), Some(provided)) => expected == provided,
            (None, _) => true,
            (Some(_), None) => false,
        }
    }
}
