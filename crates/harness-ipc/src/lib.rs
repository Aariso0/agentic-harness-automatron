//! Wire types for the harness request/response channel.
//!
//! One source of truth for both ends: the daemon (`automatron-harness`)
//! deserializes a [`UiRequest`] and serializes a [`UiResponse`] or
//! [`WireError`]; the MCP server (`automatron-mcp`) does the reverse. If a
//! payload type changes, both ends fail to compile.
//!
//! This crate is deliberately narrow: it carries the payloads, not the
//! transport, the service, or the permission gate. The newline-delimited
//! envelope lives in the daemon's `src/ipc/protocol.rs`, and the MCP client
//! reads only the two response variants it needs.

use serde::{Deserialize, Serialize};
use ui_introspection::{DoctorReport, FindResult, IntrospectionError, UITreeNode};

pub fn default_limit() -> usize {
    50
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum UiRequest {
    GetUiTree {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        root_id: Option<String>,
        #[serde(default)]
        include_collapsed: bool,
    },
    FindElement {
        query: String,
        #[serde(default = "default_limit")]
        limit: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        root_id: Option<String>,
    },
    Invalidate,
    Doctor,
    Ping,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum UiResponse {
    GetUiTree { tree: UITreeNode },
    FindElement { result: FindResult },
    Invalidate { revision: u64 },
    Doctor { report: DoctorReport },
    Pong,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WireError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl WireError {
    pub fn from_introspection(err: &IntrospectionError) -> Self {
        Self {
            code: err.code().to_string(),
            message: err.to_string(),
            retryable: err.retryable(),
            detail: None,
        }
    }

    pub fn backend_unavailable(detail: impl Into<String>) -> Self {
        Self {
            code: "BackendUnavailable".to_string(),
            message: "the accessibility layer is unavailable".to_string(),
            retryable: true,
            detail: Some(detail.into()),
        }
    }

    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self {
            code: "InvalidArgument".to_string(),
            message: message.into(),
            retryable: false,
            detail: None,
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            code: "Internal".to_string(),
            message: message.into(),
            retryable: false,
            detail: None,
        }
    }

    pub fn no_backend() -> Self {
        Self::backend_unavailable(
            "no UI backend is configured; start the daemon with `--ui-backend fixture` \
             (or a real platform backend when one exists)",
        )
    }

    pub fn coded(code: impl Into<String>, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable,
            detail: None,
        }
    }

    pub fn tool_not_found(name: &str) -> Self {
        Self::coded(
            "ToolNotFound",
            format!("no live tool named `{name}`; re-read tools/list"),
            false,
        )
    }

    pub fn server_unavailable(server: &str) -> Self {
        Self::coded(
            "ServerUnavailable",
            format!("the MCP server `{server}` is not available"),
            true,
        )
    }

    pub fn consent_denied(tool: &str) -> Self {
        Self::coded(
            "ConsentDenied",
            format!("the user denied the call to `{tool}`"),
            false,
        )
    }

    pub fn cancelled() -> Self {
        Self::coded("Cancelled", "the call was cancelled", true)
    }

    pub fn timed_out(seconds: u64) -> Self {
        Self::coded(
            "Timeout",
            format!("the call did not finish within {seconds}s"),
            true,
        )
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToolPhase {
    Started,
    Finished,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolEvent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    pub server: String,
    pub tool: String,
    pub phase: ToolPhase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<WireError>,
}

impl From<IntrospectionError> for WireError {
    fn from(err: IntrospectionError) -> Self {
        Self::from_introspection(&err)
    }
}

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for WireError {}

#[cfg(test)]
#[allow(clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn request_json_uses_the_documented_method_names() {
        let json = serde_json::to_string(&UiRequest::GetUiTree {
            root_id: None,
            include_collapsed: true,
        })
        .expect("serialize");
        assert!(json.contains("\"method\":\"get_ui_tree\""));
        assert!(json.contains("\"include_collapsed\":true"));

        let json = serde_json::to_string(&UiRequest::FindElement {
            query: "button".to_string(),
            limit: 5,
            root_id: None,
        })
        .expect("serialize");
        assert!(json.contains("\"method\":\"find_element\""));
    }

    #[test]
    fn omitted_limit_defaults_to_fifty() {
        let request: UiRequest =
            serde_json::from_str(r#"{"method":"find_element","query":"button"}"#).expect("parse");
        assert_eq!(
            request,
            UiRequest::FindElement {
                query: "button".to_string(),
                limit: 50,
                root_id: None,
            }
        );
    }

    #[test]
    fn wire_error_keeps_the_code_and_retry_hint() {
        let err = WireError::from_introspection(&IntrospectionError::InvalidQuery {
            span: Some([0, 1]),
            near: Some("x".to_string()),
        });
        assert_eq!(err.code, "InvalidQuery");
        assert!(!err.retryable);

        let err = WireError::from_introspection(&IntrospectionError::ElementStale("x".into()));
        assert!(err.retryable);
    }

    #[test]
    fn no_backend_names_the_flag_to_start_with() {
        let err = WireError::no_backend();
        assert_eq!(err.code, "BackendUnavailable");
        assert!(err.detail.as_deref().unwrap_or("").contains("--ui-backend"));
    }
}
