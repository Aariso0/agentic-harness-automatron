use crate::protocol::HarnessEvent;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Red,
    Blue,
    Grey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VisualState {
    Idle,
    Working,
    Stopped,
    Offline,
    Unknown,
}

impl VisualState {
    pub fn from_daemon(state: &str) -> Self {
        match state.to_ascii_lowercase().as_str() {
            "idle" => Self::Idle,
            "thinking" | "executing" | "listening" => Self::Working,
            "terminated" => Self::Stopped,
            _ => Self::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Working => "Working",
            Self::Stopped => "Stopped",
            Self::Offline => "Harness offline",
            Self::Unknown => "Unknown",
        }
    }

    pub fn tone(self) -> Tone {
        match self {
            Self::Idle => Tone::Red,
            Self::Working => Tone::Blue,
            Self::Stopped | Self::Offline | Self::Unknown => Tone::Grey,
        }
    }

    pub fn accepts_prompts(self) -> bool {
        matches!(self, Self::Idle | Self::Working)
    }
}

#[derive(Clone, Debug)]
pub struct StatusModel {
    state: VisualState,
    detail: Option<String>,
    stopped: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StatusView {
    pub state: VisualState,
    pub label: String,
    pub detail: Option<String>,
    pub tone: Tone,
}

impl Default for StatusModel {
    fn default() -> Self {
        Self {
            state: VisualState::Offline,
            detail: Some("Starting the harness".to_string()),
            stopped: false,
        }
    }
}

impl StatusModel {
    pub fn state(&self) -> VisualState {
        self.state
    }

    pub fn view(&self) -> StatusView {
        StatusView {
            state: self.state,
            label: self.state.label().to_string(),
            detail: self.detail.clone(),
            tone: self.state.tone(),
        }
    }

    pub fn detail(&self) -> Option<&str> {
        self.detail.as_deref()
    }

    pub fn set_connected(&mut self) {
        self.stopped = false;
        self.state = VisualState::Idle;
        self.detail = Some("Ready for a task".to_string());
    }

    pub fn set_disconnected(&mut self) {
        self.stopped = false;
        self.state = VisualState::Offline;
        self.detail = Some("Waiting for the harness".to_string());
    }

    pub fn mark_stopped(&mut self) {
        self.stopped = true;
        self.state = VisualState::Stopped;
        self.detail = Some("Stopped by operator".to_string());
    }

    pub fn mark_resumed(&mut self) {
        self.stopped = false;
        self.state = VisualState::Idle;
        self.detail = Some("Resumed".to_string());
    }

    pub fn set_note(&mut self, note: impl Into<String>) {
        self.detail = Some(note.into());
    }

    pub fn apply(&mut self, event: &HarnessEvent) {
        match event {
            HarnessEvent::StateChange { state, reason } => {
                if self.stopped {
                    return;
                }
                let next = VisualState::from_daemon(state);
                if next == VisualState::Stopped {
                    self.stopped = true;
                }
                self.state = next;
                self.detail = reason.clone().or_else(|| Some(next.label().to_string()));
            }
            HarnessEvent::ToolEvent {
                event_kind,
                tool_name,
                ..
            } => {
                if self.stopped {
                    return;
                }
                self.detail = Some(format!("{event_kind} {tool_name}"));
            }
            HarnessEvent::Error { message } => {
                self.detail = Some(message.clone());
            }
            HarnessEvent::SessionTerminated { reason } => {
                self.stopped = true;
                self.state = VisualState::Stopped;
                self.detail = Some(reason.clone());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(state: &str) -> HarnessEvent {
        HarnessEvent::StateChange {
            state: state.to_string(),
            reason: None,
        }
    }

    #[test]
    fn test_ac1_state_maps_to_exactly_one_visual_status() {
        assert_eq!(VisualState::from_daemon("Idle"), VisualState::Idle);
        for state in ["Thinking", "Executing", "Listening"] {
            assert_eq!(VisualState::from_daemon(state), VisualState::Working);
        }
        assert_eq!(VisualState::from_daemon("Terminated"), VisualState::Stopped);
    }

    #[test]
    fn test_ac1_status_labels_and_tones() {
        assert_eq!(VisualState::Idle.label(), "Idle");
        assert_eq!(VisualState::Idle.tone(), Tone::Red);
        assert_eq!(VisualState::Working.label(), "Working");
        assert_eq!(VisualState::Working.tone(), Tone::Blue);
        assert_eq!(VisualState::Stopped.label(), "Stopped");
        assert_eq!(VisualState::Stopped.tone(), Tone::Grey);
        assert_eq!(VisualState::Offline.label(), "Harness offline");
        assert_eq!(VisualState::Offline.tone(), Tone::Grey);
    }

    #[test]
    fn test_ac1_unknown_state_is_grey_and_never_red() {
        let state = VisualState::from_daemon("Paused");
        assert_eq!(state, VisualState::Unknown);
        assert_eq!(state.tone(), Tone::Grey);
        assert_eq!(state.label(), "Unknown");
        assert_ne!(state.tone(), Tone::Red);
    }

    #[test]
    fn test_ac1_default_is_offline_until_connected() {
        let model = StatusModel::default();
        assert_eq!(model.state(), VisualState::Offline);
        assert_eq!(model.state().tone(), Tone::Grey);
    }

    #[test]
    fn test_ac8_stop_ignores_working_transitions_and_tool_events() {
        let mut model = StatusModel::default();
        model.set_connected();
        model.apply(&event("Executing"));
        assert_eq!(model.state(), VisualState::Working);
        model.mark_stopped();
        model.apply(&event("Thinking"));
        assert_eq!(model.state(), VisualState::Stopped);
        model.apply(&HarnessEvent::ToolEvent {
            event_kind: "started".to_string(),
            tool_name: "read_audit_log".to_string(),
            args: serde_json::json!({}),
            output: None,
            error: None,
            risk_level: "low".to_string(),
        });
        assert_eq!(model.state(), VisualState::Stopped);
        assert_eq!(model.detail(), Some("Stopped by operator"));
    }

    #[test]
    fn test_ac8_late_idle_after_kill_keeps_stopped() {
        let mut model = StatusModel::default();
        model.set_connected();
        model.apply(&event("Terminated"));
        model.apply(&HarnessEvent::SessionTerminated {
            reason: "kill_switch".to_string(),
        });
        model.apply(&event("Idle"));
        assert_eq!(model.state(), VisualState::Stopped);
        assert_eq!(model.state().tone(), Tone::Grey);
        assert!(!model.state().accepts_prompts());
    }

    #[test]
    fn test_ac8_resume_clears_the_stopped_condition() {
        let mut model = StatusModel::default();
        model.set_connected();
        model.mark_stopped();
        model.mark_resumed();
        assert_eq!(model.state(), VisualState::Idle);
        model.apply(&event("Thinking"));
        assert_eq!(model.state(), VisualState::Working);
    }

    #[test]
    fn test_ac1_disconnect_turns_grey_offline() {
        let mut model = StatusModel::default();
        model.set_connected();
        model.apply(&event("Executing"));
        model.set_disconnected();
        assert_eq!(model.state(), VisualState::Offline);
        assert_eq!(model.state().tone(), Tone::Grey);
    }
}
