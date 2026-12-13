use crate::fs_permissions::ScopeExpansion;
use crate::ipc::ui::{UiRequest, UiResponse, WireError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiMessage {
    PromptSubmit {
        #[serde(default)]
        id: Option<String>,
        text: String,
    },
    ActionChip {
        #[serde(default)]
        id: Option<String>,
        chip: String,
    },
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
    Kill {
        #[serde(default)]
        id: Option<String>,
    },
    Resume {
        #[serde(default)]
        id: Option<String>,
    },
    Ping {
        #[serde(default)]
        id: Option<String>,
    },
    Request { id: String, request: UiRequest },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HarnessMessage {
    StateChange { state: String },
    ResponseChunk { chunk: String },
    ResponseComplete,
    Transcript { sender: String, text: String },
    ToolEvent {
        event_kind: String,
        tool_name: String,
        args: serde_json::Value,
        #[serde(skip_serializing_if = "Option::is_none")]
        output: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        risk_level: String,
    },
    ConsentRequest {
        id: String,
        path: String,
        operation: String,
        reason: String,
        is_high_risk: bool,
        requires_password: bool,
        tier: u8,
    },
    Error { message: String },
    Pong {
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<String>,
    },
    Response { id: String, result: UiResponse },
    ResponseError { id: String, error: WireError },
    SessionTerminated { reason: String },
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
}
