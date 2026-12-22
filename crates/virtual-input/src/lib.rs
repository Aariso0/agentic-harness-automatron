//! `virtual-input` — two-seat pointer and keyboard injection for the harness.
//!
//! Injects events into exactly two places:
//! 1. The **agent desktop's own seat** (default) via `wlr-virtual-pointer` and
//!    `zwp-virtual-keyboard`. The host pointer never moves.
//! 2. The **user's seat during explicit takeover** via an `evdev` uinput
//!    absolute tablet opened lazily and closed when the task ends.
//!
//! It owns the bounded action queue, the per-event deadline (250 ms), and the
//! guarantee that an emergency stop clears the queue and releases any held
//! modifiers/buttons before reporting `Cancelled`. It does no planning, no
//! language parsing, and no coordinate selection.

#![deny(missing_docs)]

pub mod agent_seat;
pub mod keys;
pub mod queue;
pub mod takeover;

pub use agent_seat::{AgentSeat, AgentSeatCapabilities, AgentSeatTransport, UnavailableAgentSeat};
pub use keys::{KeyEvent, KeySpec, Modifier, ModifierState, MouseButton};
pub use queue::{EventDispatcher, InputQueue, DEFAULT_EVENT_DEADLINE, DEFAULT_QUEUE_CAPACITY};
pub use takeover::{
    map_to_absolute, AbsolutePoint, TabletSpec, TakeoverController, TakeoverDevice,
    UnavailableTakeoverDevice,
};

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use thiserror::Error;
use ui_introspection::{CoordSpace, Rect};

/// Which seat an [`InputRequest`] targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionTarget {
    /// The nested headless agent desktop seat (default).
    AgentDesktop,
    /// The user's seat during an explicit takeover.
    Takeover,
}

/// A typed, already-resolved input action produced by `ui-action`.
///
/// Free/raw coordinates from callers are rejected unless accompanied by a
/// node-derived bounding box in the session's [`CoordSpace`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InputAction {
    /// Move the pointer to the center of `bounds` in `coord_space`.
    MoveToBounds {
        /// Bounding rectangle of the target node.
        bounds: Rect,
        /// Coordinate space the bounds belong to.
        coord_space: CoordSpace,
    },
    /// Click a mouse button at the center of `bounds` in `coord_space`.
    Click {
        /// Mouse button to click.
        button: MouseButton,
        /// Bounding rectangle of the target node.
        bounds: Rect,
        /// Coordinate space the bounds belong to.
        coord_space: CoordSpace,
        /// Number of clicks (1 = single, 2 = double, etc.). Must be >= 1.
        #[serde(default = "default_click_count")]
        click_count: u8,
    },
    /// Press and hold a mouse button at the center of `bounds`.
    ButtonDown {
        /// Mouse button to press.
        button: MouseButton,
        /// Bounding rectangle of the target node.
        bounds: Rect,
        /// Coordinate space the bounds belong to.
        coord_space: CoordSpace,
    },
    /// Release a previously pressed mouse button.
    ButtonUp {
        /// Mouse button to release.
        button: MouseButton,
    },
    /// Scroll horizontally/vertically at the current pointer position.
    Scroll {
        /// Horizontal scroll delta.
        dx: f64,
        /// Vertical scroll delta.
        dy: f64,
    },
    /// Press and release a single keysym (with optional modifiers).
    KeyPress {
        /// X11/Wayland keysym (layout-independent).
        keysym: u32,
        /// Optional modifiers held during the press.
        #[serde(default)]
        modifiers: Vec<Modifier>,
        /// Optional repeat count (>= 1). Defaults to 1.
        #[serde(default = "default_repeat_count")]
        repeat: u32,
    },
    /// Hold a key down without releasing it (tracked for release-on-stop).
    KeyDown {
        /// X11/Wayland keysym.
        keysym: u32,
    },
    /// Release a held key.
    KeyUp {
        /// X11/Wayland keysym.
        keysym: u32,
    },
    /// Type UTF-8 text into the focused control.
    TypeText {
        /// Non-empty UTF-8 text to enter.
        text: String,
    },
}

fn default_click_count() -> u8 {
    1
}

fn default_repeat_count() -> u32 {
    1
}

/// Request consumed by `virtual-input` from `ui-action`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputRequest {
    /// Target seat (`agent_desktop` or `takeover`).
    pub session: SessionTarget,
    /// Resolved node identifier from the UI snapshot.
    pub target: String,
    /// Action verb name (validated against `action`).
    pub action: String,
    /// Typed, resolved action payload.
    pub args: InputAction,
}

impl InputRequest {
    /// Validates the request before enqueueing.
    pub fn validate(&self) -> Result<(), InputError> {
        if self.target.trim().is_empty() {
            return Err(InputError::InvalidRequest(
                "target node id must not be empty".to_string(),
            ));
        }

        let expected = self.action_kind();
        if self.action != expected {
            return Err(InputError::InvalidRequest(format!(
                "action `{}` does not match args kind `{}`",
                self.action, expected
            )));
        }

        match &self.args {
            InputAction::MoveToBounds { bounds, .. } => validate_bounds(bounds)?,
            InputAction::Click {
                bounds,
                click_count,
                ..
            } => {
                validate_bounds(bounds)?;
                if *click_count == 0 {
                    return Err(InputError::InvalidRequest(
                        "click_count must be >= 1".to_string(),
                    ));
                }
            }
            InputAction::ButtonDown { bounds, .. } => validate_bounds(bounds)?,
            InputAction::ButtonUp { .. } => {}
            InputAction::Scroll { dx, dy } => {
                if !dx.is_finite() || !dy.is_finite() {
                    return Err(InputError::InvalidRequest(
                        "scroll deltas must be finite".to_string(),
                    ));
                }
            }
            InputAction::KeyPress { keysym, repeat, .. } => {
                if *keysym == 0 {
                    return Err(InputError::InvalidRequest(
                        "keysym must be non-zero".to_string(),
                    ));
                }
                if *repeat == 0 {
                    return Err(InputError::InvalidRequest(
                        "key repeat count must be >= 1".to_string(),
                    ));
                }
            }
            InputAction::KeyDown { keysym } | InputAction::KeyUp { keysym } => {
                if *keysym == 0 {
                    return Err(InputError::InvalidRequest(
                        "keysym must be non-zero".to_string(),
                    ));
                }
            }
            InputAction::TypeText { text } => {
                if text.is_empty() {
                    return Err(InputError::InvalidRequest(
                        "type_text payload must not be empty".to_string(),
                    ));
                }
            }
        }

        Ok(())
    }

    /// Returns the canonical verb string for this request's [`InputAction`].
    pub fn action_kind(&self) -> &'static str {
        match self.args {
            InputAction::MoveToBounds { .. } => "move_to_bounds",
            InputAction::Click { .. } => "click",
            InputAction::ButtonDown { .. } => "button_down",
            InputAction::ButtonUp { .. } => "button_up",
            InputAction::Scroll { .. } => "scroll",
            InputAction::KeyPress { .. } => "key_press",
            InputAction::KeyDown { .. } => "key_down",
            InputAction::KeyUp { .. } => "key_up",
            InputAction::TypeText { .. } => "type_text",
        }
    }

    /// Returns the coordinate space attached to this request, if it is a
    /// bounds-based pointer action.
    pub fn coord_space(&self) -> Option<&CoordSpace> {
        match &self.args {
            InputAction::MoveToBounds { coord_space, .. }
            | InputAction::Click { coord_space, .. }
            | InputAction::ButtonDown { coord_space, .. } => Some(coord_space),
            _ => None,
        }
    }
}

fn validate_bounds(bounds: &Rect) -> Result<(), InputError> {
    if !bounds.x.is_finite()
        || !bounds.y.is_finite()
        || !bounds.width.is_finite()
        || !bounds.height.is_finite()
    {
        return Err(InputError::InvalidRequest(
            "node bounds must contain finite numbers".to_string(),
        ));
    }
    if bounds.is_degenerate() {
        return Err(InputError::InvalidRequest(
            "node bounds are degenerate (width and height must be > 0)".to_string(),
        ));
    }
    Ok(())
}

/// Successful result produced for `ui-action`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputActionResult {
    /// Whether the event(s) were delivered to the target seat.
    pub sent: bool,
    /// Mechanism used (e.g. `"wlr_virtual_pointer"`, `"zwp_virtual_keyboard"`,
    /// `"evdev_uinput_tablet"`).
    pub method: String,
    /// End-to-end execution latency in milliseconds.
    pub latency_ms: u64,
}

/// Typed failure returned by `virtual-input`.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
#[serde(tag = "code", content = "message")]
pub enum InputError {
    /// Malformed or unknown action request.
    #[error("invalid input request: {0}")]
    InvalidRequest(String),
    /// Cancelled by an emergency stop or queue drain.
    #[error("input action cancelled: {0}")]
    Cancelled(String),
    /// Node `CoordSpace` does not match the target session's `CoordSpace`.
    #[error("coordinate space mismatch: {0}")]
    CoordinateSpaceMismatch(String),
    /// Target seat protocol or `/dev/uinput` device is unavailable.
    #[error("input device unavailable: {0}")]
    DeviceUnavailable(String),
    /// Per-event deadline expired before the compositor acknowledged the event.
    #[error("input event timed out after {0} ms")]
    Timeout(u64),
}

/// Diagnostic snapshot returned by [`InputEngine::status`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineStatus {
    /// Whether a stop signal is currently active.
    pub stopped: bool,
    /// Number of events currently queued.
    pub queued: usize,
    /// Whether the agent desktop seat is read-only due to missing protocols.
    pub agent_read_only: bool,
    /// Missing Wayland protocols on the agent desktop seat (for `doctor`).
    pub missing_agent_protocols: Vec<String>,
    /// Whether the takeover uinput tablet is currently open.
    pub takeover_device_open: bool,
    /// Number of keys/modifiers/buttons currently tracked as pressed.
    pub pressed_count: usize,
}

/// Top-level facade owning the bounded queue, agent desktop seat, and takeover
/// controller.
pub struct InputEngine {
    queue: InputQueue,
    dispatcher: Arc<TwoSeatDispatcher>,
}

struct TwoSeatDispatcher {
    agent: AgentSeat,
    takeover: TakeoverController,
}

impl EventDispatcher for TwoSeatDispatcher {
    async fn dispatch(&self, req: InputRequest) -> Result<InputActionResult, InputError> {
        match req.session {
            SessionTarget::AgentDesktop => self.agent.execute(&req).await,
            SessionTarget::Takeover => self.takeover.execute(&req).await,
        }
    }

    async fn release_all(&self) {
        self.agent.release_all().await;
        self.takeover.close().await;
    }
}

impl InputEngine {
    /// Builds an `InputEngine` with the default queue capacity (64) and
    /// per-event deadline (250 ms).
    pub fn new(agent: AgentSeat, takeover: TakeoverController) -> Self {
        Self::with_config(
            agent,
            takeover,
            DEFAULT_QUEUE_CAPACITY,
            DEFAULT_EVENT_DEADLINE,
        )
    }

    /// Builds an `InputEngine` with explicit queue capacity and deadline.
    pub fn with_config(
        agent: AgentSeat,
        takeover: TakeoverController,
        capacity: usize,
        deadline: std::time::Duration,
    ) -> Self {
        let dispatcher = Arc::new(TwoSeatDispatcher { agent, takeover });
        let queue = InputQueue::new(Arc::clone(&dispatcher), capacity, deadline);
        Self { queue, dispatcher }
    }

    /// Validates and enqueues a request, returning its outcome once executed or
    /// cancelled.
    pub async fn enqueue(&self, request: InputRequest) -> Result<InputActionResult, InputError> {
        request.validate()?;
        self.queue.enqueue(request).await
    }

    /// Emergency stop: clears the queue, cancels pending work, and releases all
    /// held keys, modifiers, and mouse buttons on both seats.
    pub async fn stop(&self) -> usize {
        self.queue.stop().await
    }

    /// Clears the emergency stop flag so new requests can be accepted again.
    pub async fn reset_stop(&self) {
        self.queue.reset_stop().await;
    }

    /// Returns a point-in-time status report (also used by `doctor`).
    pub async fn status(&self) -> EngineStatus {
        let caps = self.dispatcher.agent.capabilities();
        let pressed_count = self.dispatcher.agent.pressed_count().await
            + self.dispatcher.takeover.pressed_count().await;
        EngineStatus {
            stopped: self.queue.is_stopped(),
            queued: self.queue.len().await,
            agent_read_only: caps.is_read_only(),
            missing_agent_protocols: caps.missing_protocols(),
            takeover_device_open: self.dispatcher.takeover.is_open().await,
            pressed_count,
        }
    }
}
