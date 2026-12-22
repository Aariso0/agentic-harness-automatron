//! Bounds-derived pointer/keyboard fallback using [`virtual_input::InputEngine`].
//!
//! Only called when a node exposes **no** native accessibility action.
//! Coordinates are derived strictly from the node's bounds inside the
//! snapshot's [`CoordSpace`]; a mismatch is a hard error (R12.5).

use crate::ActionError;
use ui_introspection::{CoordSpace, Rect};
use virtual_input::{
    InputAction, InputActionResult, InputEngine, InputError, InputRequest, MouseButton,
    SessionTarget,
};

/// Executes a bounds-derived `virtual-input` action against `node_id`.
pub async fn execute_pointer_fallback(
    input: &InputEngine,
    session: SessionTarget,
    node_id: &str,
    action: &str,
    args: Option<&serde_json::Value>,
    bounds: Option<Rect>,
    snapshot_coord_space: CoordSpace,
    session_coord_space: CoordSpace,
) -> Result<InputActionResult, ActionError> {
    if snapshot_coord_space != session_coord_space {
        return Err(ActionError::CoordinateSpaceMismatch(format!(
            "snapshot origin `{}`/scale {} does not match session origin `{}`/scale {}",
            snapshot_coord_space.origin,
            snapshot_coord_space.scale,
            session_coord_space.origin,
            session_coord_space.scale
        )));
    }

    let req_args = match action {
        "click" | "press" | "activate" => {
            let bounds = bounds.ok_or_else(|| ActionError::ActionNotOffered {
                node_id: node_id.to_string(),
                action: action.to_string(),
                reason: "node has no bounds for pointer fallback".to_string(),
            })?;
            InputAction::Click {
                button: MouseButton::Left,
                bounds,
                coord_space: snapshot_coord_space,
                click_count: 1,
            }
        }
        "double_click" => {
            let bounds = bounds.ok_or_else(|| ActionError::ActionNotOffered {
                node_id: node_id.to_string(),
                action: action.to_string(),
                reason: "node has no bounds for pointer fallback".to_string(),
            })?;
            InputAction::Click {
                button: MouseButton::Left,
                bounds,
                coord_space: snapshot_coord_space,
                click_count: 2,
            }
        }
        "right_click" => {
            let bounds = bounds.ok_or_else(|| ActionError::ActionNotOffered {
                node_id: node_id.to_string(),
                action: action.to_string(),
                reason: "node has no bounds for pointer fallback".to_string(),
            })?;
            InputAction::Click {
                button: MouseButton::Right,
                bounds,
                coord_space: snapshot_coord_space,
                click_count: 1,
            }
        }
        "type_text" => {
            let text = args
                .and_then(|v| v.get("text"))
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| ActionError::ActionNotOffered {
                    node_id: node_id.to_string(),
                    action: action.to_string(),
                    reason: "missing string `text` argument".to_string(),
                })?;
            InputAction::TypeText {
                text: text.to_string(),
            }
        }
        other => {
            return Err(ActionError::ActionNotOffered {
                node_id: node_id.to_string(),
                action: other.to_string(),
                reason: "unsupported fallback action".to_string(),
            });
        }
    };

    let req = InputRequest {
        session,
        target: node_id.to_string(),
        action: match &req_args {
            InputAction::Click { .. } => "click",
            InputAction::TypeText { .. } => "type_text",
            _ => unreachable!("only Click and TypeText constructed above"),
        }
        .to_string(),
        args: req_args,
    };

    input.enqueue(req).await.map_err(|err| match err {
        InputError::CoordinateSpaceMismatch(msg) => ActionError::CoordinateSpaceMismatch(msg),
        other => ActionError::ExecutionFailed(other.to_string()),
    })
}
