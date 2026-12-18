use crate::fs_permissions::ScopeExpansion;
use crate::ipc::ui::{UiRequest, UiResponse, WireError};
use serde::{Deserialize, Serialize};

/// Declares the purpose of a long-lived IPC client connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientRole {
    DesktopUi,
    Other,
}

/// Incoming messages sent from the Qt UI to the Rust Harness.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiMessage {
    /// Identifies a client immediately after it connects.
    ClientHello { role: ClientRole },
    /// User submitted a text prompt from the chat input.
    PromptSubmit {
        #[serde(default)]
        id: Option<String>,
        text: String,
    },
    /// User clicked one of the quick action chips (Summarize, Code, Search, Stop).
    ActionChip {
        #[serde(default)]
        id: Option<String>,
        chip: String,
    },
    /// User answered a consent prompt dialog (Tier 1 or Tier 2).
    ConsentResponse {
        #[serde(default)]
        id: Option<String>,
        request_id: String,
        approved: bool,
        scope_expansion: ScopeExpansion,
        #[serde(default)]
        password_provided: Option<String>,
        #[serde(default)]
        operator_notes: Option<String>,
    },
    /// Emergency stop triggered from the red Kill Switch button (■).
    Kill {
        #[serde(default)]
        id: Option<String>,
    },
    /// Resume agent from Terminated or Paused state.
    Resume {
        #[serde(default)]
        id: Option<String>,
    },
    /// Request the current daemon lifecycle status.
    GetSessionStatus {
        #[serde(default)]
        id: Option<String>,
    },
    /// Keep-alive ping from UI.
    Ping {
        #[serde(default)]
        id: Option<String>,
    },
    /// A request/response tool call from a non-UI client (the MCP server).
    ///
    /// The id is echoed on [`HarnessMessage::Response`] or
    /// [`HarnessMessage::ResponseError`] so a client can await one result while
    /// broadcasts and other clients' traffic continue on the same connection.
    Request { id: String, request: UiRequest },
}

/// Outgoing messages sent from the Rust Harness to the Qt UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HarnessMessage {
    /// Synchronizes the 5-state machine (Idle, Listening, Thinking, Executing, Terminated).
    StateChange { state: String },
    /// Streaming token/chunk of AI response.
    ResponseChunk { chunk: String },
    /// End of current AI response.
    ResponseComplete,
    /// Chat transcript message bubble update.
    Transcript { sender: String, text: String },
    /// Tool execution lifecycle notification.
    ToolEvent {
        event_kind: String, // "started", "completed", "failed"
        tool_name: String,
        args: serde_json::Value,
        #[serde(skip_serializing_if = "Option::is_none")]
        output: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        risk_level: String, // "low", "medium", "high"
    },
    /// Out-of-scope or high-risk operation requiring human operator consent.
    ConsentRequest {
        id: String,
        path: String,
        operation: String,
        reason: String,
        is_high_risk: bool,
        requires_password: bool,
        tier: u8, // 1 = General Consent, 2 = Credential Gate
    },
    /// Error message to display in UI.
    Error { message: String },
    /// Response to keep-alive ping.
    Pong {
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<String>,
    },
    /// Successful response to a [`UiMessage::Request`].
    Response { id: String, result: UiResponse },
    /// Failed response to a [`UiMessage::Request`].
    ResponseError { id: String, error: WireError },
    /// Confirms the session has terminated cleanly.
    SessionTerminated { reason: String },
    /// Snapshot returned by `get_session_status`.
    SessionStatus {
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        running: bool,
        ui_attached: bool,
        scope: Vec<String>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_error_serializes_with_the_response_error_tag() {
        let msg = HarnessMessage::ResponseError {
            id: "abc".to_string(),
            error: WireError::invalid_argument("bad query"),
        };
        let json = serde_json::to_string(&msg).expect("serialize");
        eprintln!("{json}");
        let value: serde_json::Value = serde_json::from_str(&json).expect("parse");
        assert_eq!(value["type"], "response_error");
        assert_eq!(value["error"]["code"], "InvalidArgument");
    }

    #[test]
    fn client_hello_uses_a_general_role_name() {
        let json = serde_json::to_string(&UiMessage::ClientHello {
            role: ClientRole::DesktopUi,
        })
        .expect("serialize");
        assert_eq!(json, r#"{"type":"client_hello","role":"desktop_ui"}"#);
        let decoded: UiMessage = serde_json::from_str(&json).expect("deserialize");
        assert!(matches!(
            decoded,
            UiMessage::ClientHello {
                role: ClientRole::DesktopUi
            }
        ));
    }
}
