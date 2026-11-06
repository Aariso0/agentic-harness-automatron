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

/// Default `find_element` limit, matching `docs/protocol.md` §4.
pub fn default_limit() -> usize {
    50
}

/// A model-facing request. Wire shape: `{"method": "...", ...}`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum UiRequest {
    /// Full or scoped tree snapshot.
    GetUiTree {
        /// Structural path from a previous snapshot; absent means the desktop.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        root_id: Option<String>,
        /// Whether to walk children of collapsed containers.
        #[serde(default)]
        include_collapsed: bool,
    },
    /// Targeted selector lookup.
    FindElement {
        /// Selector string (see `docs/protocol.md` §5).
        query: String,
        /// Maximum number of matches; omitted means 50.
        #[serde(default = "default_limit")]
        limit: usize,
        /// Structural path from a previous snapshot; absent means the desktop.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        root_id: Option<String>,
    },
    /// Drop the cached snapshot and advance the revision.
    Invalidate,
    /// Report platform/backend prerequisites.
    Doctor,
    /// Liveness check for the request/response channel.
    Ping,
}

/// The successful half of a request/response pair.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum UiResponse {
    GetUiTree { tree: UITreeNode },
    FindElement { result: FindResult },
    Invalidate { revision: u64 },
    Doctor { report: DoctorReport },
    Pong,
}

/// The wire error shape from `docs/protocol.md` §6.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WireError {
    /// Stable protocol code, e.g. `"InvalidQuery"`.
    pub code: String,
    /// Human-readable description.
    pub message: String,
    /// Hint only; the caller decides whether to retry.
    pub retryable: bool,
    /// Optional structured detail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl WireError {
    /// Copies the stable code, message, and retry hint from a typed error.
    pub fn from_introspection(err: &IntrospectionError) -> Self {
        Self {
            code: err.code().to_string(),
            message: err.to_string(),
            retryable: err.retryable(),
            detail: None,
        }
    }

    /// The accessibility layer is not reachable.
    pub fn backend_unavailable(detail: impl Into<String>) -> Self {
        Self {
            code: "BackendUnavailable".to_string(),
            message: "the accessibility layer is unavailable".to_string(),
            retryable: true,
            detail: Some(detail.into()),
        }
    }

    /// A well-formed parameter carried a wrong value.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self {
            code: "InvalidArgument".to_string(),
            message: message.into(),
            retryable: false,
            detail: None,
        }
    }

    /// A bug on the daemon side.
    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            code: "Internal".to_string(),
            message: message.into(),
            retryable: false,
            detail: None,
        }
    }

    /// No UI backend was selected for this daemon (`--ui-backend none`).
    pub fn no_backend() -> Self {
        Self::backend_unavailable(
            "no UI backend is configured; start the daemon with `--ui-backend fixture` \
             (or a real platform backend when one exists)",
        )
    }

    /// Builds an error from the v2 vocabulary in `docs/protocol.md` §19.
    pub fn coded(code: impl Into<String>, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable,
            detail: None,
        }
    }

    /// The tool is not in the live catalog (never registered, or its server
    /// crashed and was removed).
    pub fn tool_not_found(name: &str) -> Self {
        Self::coded(
            "ToolNotFound",
            format!("no live tool named `{name}`; re-read tools/list"),
            false,
        )
    }

    /// The server is known but cannot serve a call right now.
    pub fn server_unavailable(server: &str) -> Self {
        Self::coded(
            "ServerUnavailable",
            format!("the MCP server `{server}` is not available"),
            true,
        )
    }

    /// The user refused a mutation. The same call must not be retried.
    pub fn consent_denied(tool: &str) -> Self {
        Self::coded(
            "ConsentDenied",
            format!("the user denied the call to `{tool}`"),
            false,
        )
    }

    /// A kill or cancel aborted the call.
    pub fn cancelled() -> Self {
        Self::coded("Cancelled", "the call was cancelled", true)
    }

    /// The call exceeded its deadline.
    pub fn timed_out(seconds: u64) -> Self {
        Self::coded(
            "Timeout",
            format!("the call did not finish within {seconds}s"),
            true,
        )
    }
}

/// Lifecycle phase of one tool call, for `docs/protocol.md` §16 `tool_event`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToolPhase {
    /// The gateway accepted the call and is about to dispatch it.
    Started,
    /// The call returned (successfully or with a typed tool-level error).
    Finished,
}

/// A tool-call lifecycle broadcast. Display data only: the UI must not derive
/// consent from it, and the agent never sees it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolEvent {
    /// The task that issued the call, when one is in flight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    /// Namespaced server id, e.g. `ui`.
    pub server: String,
    /// Bare tool name on that server, e.g. `get_ui_tree`.
    pub tool: String,
    /// Start or finish.
    pub phase: ToolPhase,
    /// Present on the finished phase.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    /// Present when the finished call failed.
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
// `panic!` is how these tests fail; the workspace's clippy `panic` warn is for
// production code.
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
