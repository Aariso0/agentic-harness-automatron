use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Once,
    Session,
    Persistent,
}

impl Scope {
    pub fn parse(value: &str) -> Option<Self> {
        match value.to_ascii_lowercase().as_str() {
            "once" => Some(Self::Once),
            "session" => Some(Self::Session),
            "persistent" => Some(Self::Persistent),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ConsentDetails {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args_summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risk: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
}

fn default_tier() -> u8 {
    1
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConsentRequestData {
    pub id: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub operation: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub is_high_risk: bool,
    #[serde(default)]
    pub requires_password: bool,
    #[serde(default = "default_tier")]
    pub tier: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consent: Option<ConsentDetails>,
}

impl ConsentRequestData {
    pub fn effective_tier(&self) -> u8 {
        if self.tier == 0 {
            if self.requires_password || self.is_high_risk {
                2
            } else {
                1
            }
        } else {
            self.tier
        }
    }

    pub fn target(&self) -> String {
        if !self.path.is_empty() {
            return self.path.clone();
        }
        if let Some(target) = self
            .consent
            .as_ref()
            .and_then(|consent| consent.target.clone())
        {
            return target;
        }
        if !self.operation.is_empty() {
            return self.operation.clone();
        }
        self.id.clone()
    }

    pub fn risk_label(&self) -> String {
        if let Some(risk) = self
            .consent
            .as_ref()
            .and_then(|consent| consent.risk.clone())
        {
            return risk;
        }
        if self.is_high_risk {
            "high".to_string()
        } else {
            "mutation".to_string()
        }
    }

    pub fn args_summary(&self) -> Option<String> {
        self.consent
            .as_ref()
            .and_then(|consent| consent.args_summary.clone())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HarnessEvent {
    StateChange {
        state: String,
        #[serde(default)]
        reason: Option<String>,
    },
    ResponseChunk {
        chunk: String,
    },
    ResponseComplete,
    Transcript {
        sender: String,
        text: String,
    },
    ToolEvent {
        event_kind: String,
        tool_name: String,
        #[serde(default)]
        args: serde_json::Value,
        #[serde(default)]
        output: Option<String>,
        #[serde(default)]
        error: Option<String>,
        #[serde(default)]
        risk_level: String,
    },
    ConsentRequest(ConsentRequestData),
    Error {
        message: String,
    },
    Pong {
        #[serde(default)]
        id: Option<String>,
    },
    SessionTerminated {
        reason: String,
    },
    #[serde(other)]
    Unknown,
}

pub fn decode(line: &str) -> Option<HarnessEvent> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    serde_json::from_str(line).ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiCommand {
    PromptSubmit {
        text: String,
    },
    ConsentResponse {
        request_id: String,
        approved: bool,
        scope: Scope,
        password: Option<String>,
        notes: Option<String>,
    },
    Kill,
    Resume,
    Ping,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Outbound<'a> {
    PromptSubmit {
        text: &'a str,
    },
    ConsentResponse {
        request_id: &'a str,
        approved: bool,
        scope_expansion: Scope,
        password_provided: Option<&'a str>,
        operator_notes: Option<&'a str>,
    },
    Kill,
    Resume,
    Ping,
}

impl UiCommand {
    pub fn to_line(&self) -> String {
        let outbound = match self {
            Self::PromptSubmit { text } => Outbound::PromptSubmit { text },
            Self::ConsentResponse {
                request_id,
                approved,
                scope,
                password,
                notes,
            } => Outbound::ConsentResponse {
                request_id,
                approved: *approved,
                scope_expansion: *scope,
                password_provided: password.as_deref(),
                operator_notes: notes.as_deref(),
            },
            Self::Kill => Outbound::Kill,
            Self::Resume => Outbound::Resume,
            Self::Ping => Outbound::Ping,
        };
        let mut line = serde_json::to_string(&outbound).unwrap_or_else(|_| "{}".to_string());
        line.push('\n');
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(line: &str) -> serde_json::Value {
        serde_json::from_str(line.trim()).expect("valid json line")
    }

    #[test]
    fn test_ac2_decodes_every_daemon_message() {
        let state = decode(r#"{"type":"state_change","state":"Executing"}"#);
        assert!(matches!(
            state,
            Some(HarnessEvent::StateChange { ref state, .. }) if state == "Executing"
        ));

        let chunk = decode(r#"{"type":"response_chunk","chunk":"hello "}"#);
        assert!(matches!(chunk, Some(HarnessEvent::ResponseChunk { .. })));

        assert_eq!(
            decode(r#"{"type":"response_complete"}"#),
            Some(HarnessEvent::ResponseComplete)
        );

        let transcript = decode(r#"{"type":"transcript","sender":"Agent","text":"done"}"#);
        assert!(matches!(
            transcript,
            Some(HarnessEvent::Transcript { ref sender, .. }) if sender == "Agent"
        ));

        let tool = decode(
            r#"{"type":"tool_event","event_kind":"started","tool_name":"read_audit_log","args":{"path":"audit/audit.log"},"output":null,"error":null,"risk_level":"low"}"#,
        );
        assert!(matches!(
            tool,
            Some(HarnessEvent::ToolEvent { ref tool_name, .. }) if tool_name == "read_audit_log"
        ));

        let consent = decode(
            r#"{"type":"consent_request","id":"req-42","path":"/vault/keys.json","operation":"Read","reason":"agent wants to read the vault","is_high_risk":true,"requires_password":true,"tier":2}"#,
        );
        match consent {
            Some(HarnessEvent::ConsentRequest(data)) => {
                assert_eq!(data.id, "req-42");
                assert_eq!(data.effective_tier(), 2);
                assert_eq!(data.target(), "/vault/keys.json");
            }
            other => panic!("expected consent request, got {other:?}"),
        }

        assert!(matches!(
            decode(r#"{"type":"error","message":"boom"}"#),
            Some(HarnessEvent::Error { .. })
        ));
        assert!(matches!(
            decode(r#"{"type":"pong"}"#),
            Some(HarnessEvent::Pong { .. })
        ));
        assert!(matches!(
            decode(r#"{"type":"session_terminated","reason":"kill_switch"}"#),
            Some(HarnessEvent::SessionTerminated { .. })
        ));
    }

    #[test]
    fn test_ac2_v2_consent_details_are_kept() {
        let event = decode(
            r#"{"type":"consent_request","id":"req-7","consent":{"target":"firefox › Search — button","args_summary":"click {node_id: \"0/3/7\"}","risk":"mutation"}}"#,
        );
        match event {
            Some(HarnessEvent::ConsentRequest(data)) => {
                assert_eq!(data.target(), "firefox › Search — button");
                assert_eq!(data.risk_label(), "mutation");
                assert_eq!(
                    data.args_summary().as_deref(),
                    Some("click {node_id: \"0/3/7\"}")
                );
                assert_eq!(data.effective_tier(), 1);
            }
            other => panic!("expected consent request, got {other:?}"),
        }
    }

    #[test]
    fn test_ac2_unknown_type_is_ignored_and_malformed_is_skipped() {
        assert_eq!(
            decode(r#"{"type":"plan_update","task_id":"t"}"#),
            Some(HarnessEvent::Unknown)
        );
        assert_eq!(decode("not json"), None);
        assert_eq!(decode(""), None);
    }

    #[test]
    fn test_ac3_encodes_prompt_and_control_messages() {
        let prompt = UiCommand::PromptSubmit {
            text: "read the audit log".to_string(),
        }
        .to_line();
        assert!(prompt.ends_with('\n'));
        assert_eq!(prompt.matches('\n').count(), 1);
        let prompt = value(&prompt);
        assert_eq!(prompt["type"], "prompt_submit");
        assert_eq!(prompt["text"], "read the audit log");

        assert_eq!(value(&UiCommand::Kill.to_line())["type"], "kill");
        assert_eq!(value(&UiCommand::Resume.to_line())["type"], "resume");
        assert_eq!(value(&UiCommand::Ping.to_line())["type"], "ping");
    }

    #[test]
    fn test_ac3_consent_response_uses_snake_case_scope() {
        let line = UiCommand::ConsentResponse {
            request_id: "req-42".to_string(),
            approved: true,
            scope: Scope::Session,
            password: Some("secret".to_string()),
            notes: None,
        }
        .to_line();
        let json = value(&line);
        assert_eq!(json["type"], "consent_response");
        assert_eq!(json["request_id"], "req-42");
        assert_eq!(json["approved"], true);
        assert_eq!(json["scope_expansion"], "session");
        assert_eq!(json["password_provided"], "secret");
    }

    #[test]
    fn test_ac3_newlines_are_escaped_not_embedded() {
        let line = UiCommand::PromptSubmit {
            text: "line one\nline two".to_string(),
        }
        .to_line();
        assert_eq!(line.matches('\n').count(), 1);
        assert!(line.ends_with('\n'));
        assert_eq!(value(&line)["text"], "line one\nline two");
    }

    #[test]
    fn test_ac7_denial_has_no_password() {
        let line = UiCommand::ConsentResponse {
            request_id: "req-1".to_string(),
            approved: false,
            scope: Scope::Once,
            password: None,
            notes: None,
        }
        .to_line();
        let json = value(&line);
        assert_eq!(json["approved"], false);
        assert_eq!(json["password_provided"], serde_json::Value::Null);
    }
}
