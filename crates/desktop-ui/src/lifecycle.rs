use crate::status::VisualState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleCommand {
    Show,
    Hide,
    Toggle,
    Stop,
    Resume,
    Quit,
}

pub fn command_from_args(args: &[String]) -> Option<LifecycleCommand> {
    args.iter().skip(1).find_map(|arg| match arg.as_str() {
        "--toggle" => Some(LifecycleCommand::Toggle),
        _ => None,
    })
}

pub fn next_visibility(current: bool, command: LifecycleCommand) -> Option<bool> {
    match command {
        LifecycleCommand::Show => Some(true),
        LifecycleCommand::Hide => Some(false),
        LifecycleCommand::Toggle => Some(!current),
        LifecycleCommand::Stop | LifecycleCommand::Resume | LifecycleCommand::Quit => None,
    }
}

pub fn tray_enabled(state: VisualState, command: LifecycleCommand) -> bool {
    match command {
        LifecycleCommand::Stop => state.accepts_prompts(),
        LifecycleCommand::Resume => state == VisualState::Stopped,
        LifecycleCommand::Show
        | LifecycleCommand::Hide
        | LifecycleCommand::Toggle
        | LifecycleCommand::Quit => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn test_ac12_toggle_argv_is_recognised() {
        assert_eq!(
            command_from_args(&args(&["automatron-ui", "--toggle"])),
            Some(LifecycleCommand::Toggle)
        );
        assert_eq!(
            command_from_args(&args(&["automatron-ui", "--socket", "/tmp/x"])),
            None
        );
    }

    #[test]
    fn test_ac12_visibility_transitions() {
        assert_eq!(next_visibility(false, LifecycleCommand::Toggle), Some(true));
        assert_eq!(next_visibility(true, LifecycleCommand::Toggle), Some(false));
        assert_eq!(next_visibility(false, LifecycleCommand::Show), Some(true));
        assert_eq!(next_visibility(true, LifecycleCommand::Hide), Some(false));
        assert_eq!(next_visibility(true, LifecycleCommand::Stop), None);
        assert_eq!(next_visibility(true, LifecycleCommand::Quit), None);
    }

    #[test]
    fn test_ac12_tray_items_are_enabled_by_state() {
        assert!(tray_enabled(VisualState::Idle, LifecycleCommand::Stop));
        assert!(tray_enabled(VisualState::Working, LifecycleCommand::Stop));
        assert!(!tray_enabled(VisualState::Stopped, LifecycleCommand::Stop));
        assert!(!tray_enabled(VisualState::Offline, LifecycleCommand::Stop));
        assert!(tray_enabled(VisualState::Stopped, LifecycleCommand::Resume));
        assert!(!tray_enabled(VisualState::Idle, LifecycleCommand::Resume));
        assert!(tray_enabled(VisualState::Offline, LifecycleCommand::Show));
        assert!(tray_enabled(VisualState::Offline, LifecycleCommand::Quit));
    }
}
