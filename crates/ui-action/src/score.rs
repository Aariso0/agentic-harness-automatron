//! Deterministic feature extraction for candidate shortlisting.
//!
//! No semantic or model-based ranking lives here: only deterministic token
//! overlap with the task string, role eligibility, visibility, enabled state,
//! and focus bonus.

use ui_introspection::{Role, WireNode};

/// Returns `true` if `role` represents an interactive/actionable control.
pub fn is_actionable_role(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::Link
            | Role::TextField
            | Role::Checkbox
            | Role::RadioButton
            | Role::Switch
            | Role::SpinButton
            | Role::MenuItem
            | Role::Tab
            | Role::ListItem
            | Role::ComboBox
            | Role::Slider
            | Role::TreeItem
    )
}

/// Computes a deterministic integer score for sorting candidates before
/// truncating to `<= 32`.
pub fn score_node(node: &WireNode, task_tokens: &[String]) -> u32 {
    let mut score: u32 = 0;

    if let Some(name) = node.name.as_deref() {
        let lower = name.to_ascii_lowercase();
        for tok in task_tokens {
            if !tok.is_empty() && lower.contains(tok) {
                score = score.saturating_add(10);
            }
        }
    }

    if node.state.focused == Some(true) {
        score = score.saturating_add(5);
    }

    if matches!(node.role, Role::Button | Role::TextField | Role::Link) {
        score = score.saturating_add(2);
    }

    score
}

/// Splits a task string into lowercased alphanumeric tokens for overlap scoring.
pub fn tokenize_task(task: &str) -> Vec<String> {
    task.split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.len() >= 2)
        .map(|s| s.to_ascii_lowercase())
        .collect()
}
