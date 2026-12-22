//! Agent desktop seat backend (`wlr-virtual-pointer` + `zwp-virtual-keyboard`).
//!
//! Only ever addresses the nested headless compositor's own seat. The host
//! pointer is never touched. If either protocol is absent, the seat reports
//! read-only so `doctor` can name the missing protocol.

use crate::keys::{KeyEvent, ModifierState, MouseButton};
use crate::{InputAction, InputActionResult, InputError, InputRequest};
use std::future::Future;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;
use ui_introspection::CoordSpace;

/// Protocols discovered on the nested Wayland seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentSeatCapabilities {
    /// Whether `wlr-virtual-pointer` is bound.
    pub virtual_pointer: bool,
    /// Whether `zwp-virtual-keyboard` is bound.
    pub virtual_keyboard: bool,
}

impl AgentSeatCapabilities {
    /// Both protocols bound (full read/write agent seat).
    pub const FULL: Self = Self {
        virtual_pointer: true,
        virtual_keyboard: true,
    };

    /// Neither protocol bound (read-only seat).
    pub const NONE: Self = Self {
        virtual_pointer: false,
        virtual_keyboard: false,
    };

    /// Returns `true` when either required virtual-input protocol is missing.
    pub const fn is_read_only(&self) -> bool {
        !self.virtual_pointer || !self.virtual_keyboard
    }

    /// Names every missing protocol for `doctor` reporting.
    pub fn missing_protocols(&self) -> Vec<String> {
        let mut missing = Vec::new();
        if !self.virtual_pointer {
            missing.push("wlr-virtual-pointer".to_string());
        }
        if !self.virtual_keyboard {
            missing.push("zwp-virtual-keyboard".to_string());
        }
        missing
    }
}

/// Transport seam for the nested Wayland seat.
///
/// The real `wayland-client` + `wayland-protocols-wlr` implementation plugs in
/// here behind the `wayland-seat` feature; tests supply an in-memory mock.
pub trait AgentSeatTransport: Send + Sync + 'static {
    /// Reported protocol capabilities for this seat.
    fn capabilities(&self) -> AgentSeatCapabilities;

    /// Moves the virtual pointer to `(x, y)` inside the seat's `CoordSpace`.
    fn move_pointer(&self, x: f64, y: f64) -> impl Future<Output = Result<(), InputError>> + Send;

    /// Sets the virtual pointer button state (`pressed = true/false`).
    fn button(
        &self,
        button: MouseButton,
        pressed: bool,
    ) -> impl Future<Output = Result<(), InputError>> + Send;

    /// Sends a relative scroll delta on the virtual pointer.
    fn scroll(&self, dx: f64, dy: f64) -> impl Future<Output = Result<(), InputError>> + Send;

    /// Sends a keysym press or release on `zwp-virtual-keyboard`.
    fn keysym(
        &self,
        keysym: u32,
        pressed: bool,
    ) -> impl Future<Output = Result<(), InputError>> + Send;

    /// Sends UTF-8 text entry on `zwp-virtual-keyboard`.
    fn type_text(&self, text: String) -> impl Future<Output = Result<(), InputError>> + Send;
}

/// Object-safe wrapper around [`AgentSeatTransport`].
trait DynAgentTransport: Send + Sync + 'static {
    fn capabilities(&self) -> AgentSeatCapabilities;
    fn move_pointer<'a>(
        &'a self,
        x: f64,
        y: f64,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>>;
    fn button<'a>(
        &'a self,
        button: MouseButton,
        pressed: bool,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>>;
    fn scroll<'a>(
        &'a self,
        dx: f64,
        dy: f64,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>>;
    fn keysym<'a>(
        &'a self,
        keysym: u32,
        pressed: bool,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>>;
    fn type_text<'a>(
        &'a self,
        text: String,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>>;
}

impl<T: AgentSeatTransport> DynAgentTransport for T {
    fn capabilities(&self) -> AgentSeatCapabilities {
        self.capabilities()
    }
    fn move_pointer<'a>(
        &'a self,
        x: f64,
        y: f64,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>> {
        Box::pin(self.move_pointer(x, y))
    }
    fn button<'a>(
        &'a self,
        button: MouseButton,
        pressed: bool,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>> {
        Box::pin(self.button(button, pressed))
    }
    fn scroll<'a>(
        &'a self,
        dx: f64,
        dy: f64,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>> {
        Box::pin(self.scroll(dx, dy))
    }
    fn keysym<'a>(
        &'a self,
        keysym: u32,
        pressed: bool,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>> {
        Box::pin(self.keysym(keysym, pressed))
    }
    fn type_text<'a>(
        &'a self,
        text: String,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>> {
        Box::pin(self.type_text(text))
    }
}

/// Fallback transport used when no nested Wayland compositor is attached.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnavailableAgentSeat;

impl AgentSeatTransport for UnavailableAgentSeat {
    fn capabilities(&self) -> AgentSeatCapabilities {
        AgentSeatCapabilities::NONE
    }

    async fn move_pointer(&self, _x: f64, _y: f64) -> Result<(), InputError> {
        Err(InputError::DeviceUnavailable(
            "wlr-virtual-pointer is not bound".to_string(),
        ))
    }

    async fn button(&self, _button: MouseButton, _pressed: bool) -> Result<(), InputError> {
        Err(InputError::DeviceUnavailable(
            "wlr-virtual-pointer is not bound".to_string(),
        ))
    }

    async fn scroll(&self, _dx: f64, _dy: f64) -> Result<(), InputError> {
        Err(InputError::DeviceUnavailable(
            "wlr-virtual-pointer is not bound".to_string(),
        ))
    }

    async fn keysym(&self, _keysym: u32, _pressed: bool) -> Result<(), InputError> {
        Err(InputError::DeviceUnavailable(
            "zwp-virtual-keyboard is not bound".to_string(),
        ))
    }

    async fn type_text(&self, _text: String) -> Result<(), InputError> {
        Err(InputError::DeviceUnavailable(
            "zwp-virtual-keyboard is not bound".to_string(),
        ))
    }
}

/// Executes actions strictly against the nested agent desktop seat.
pub struct AgentSeat {
    coord_space: CoordSpace,
    transport: Arc<dyn DynAgentTransport>,
    state: Arc<Mutex<ModifierState>>,
}

impl AgentSeat {
    /// Creates an `AgentSeat` bound to `coord_space` and `transport`.
    pub fn new<T: AgentSeatTransport>(coord_space: CoordSpace, transport: T) -> Self {
        Self {
            coord_space,
            transport: Arc::new(transport),
            state: Arc::new(Mutex::new(ModifierState::new())),
        }
    }

    /// Returns the discovered Wayland protocol capabilities.
    pub fn capabilities(&self) -> AgentSeatCapabilities {
        self.transport.capabilities()
    }

    /// Returns the seat's declared [`CoordSpace`].
    pub fn coord_space(&self) -> &CoordSpace {
        &self.coord_space
    }

    /// Number of keys, modifiers, and buttons currently held on this seat.
    pub async fn pressed_count(&self) -> usize {
        self.state.lock().await.pressed_count()
    }

    /// Validates coordinate space and protocol availability, then executes `req`.
    pub async fn execute(&self, req: &InputRequest) -> Result<InputActionResult, InputError> {
        let start = Instant::now();
        let caps = self.transport.capabilities();

        if let Some(cs) = req.coord_space() {
            if *cs != self.coord_space {
                return Err(InputError::CoordinateSpaceMismatch(format!(
                    "request origin `{}`/scale {} does not match agent seat origin `{}`/scale {}",
                    cs.origin, cs.scale, self.coord_space.origin, self.coord_space.scale
                )));
            }
        }

        let method = match &req.args {
            InputAction::MoveToBounds { bounds, .. } => {
                if !caps.virtual_pointer {
                    return Err(InputError::DeviceUnavailable(
                        "wlr-virtual-pointer is not bound".to_string(),
                    ));
                }
                let (cx, cy) = bounds_center(bounds);
                self.transport.move_pointer(cx, cy).await?;
                "wlr_virtual_pointer"
            }
            InputAction::Click {
                button,
                bounds,
                click_count,
                ..
            } => {
                if !caps.virtual_pointer {
                    return Err(InputError::DeviceUnavailable(
                        "wlr-virtual-pointer is not bound".to_string(),
                    ));
                }
                let (cx, cy) = bounds_center(bounds);
                self.transport.move_pointer(cx, cy).await?;
                for _ in 0..*click_count {
                    self.state.lock().await.button_down(*button);
                    self.transport.button(*button, true).await?;
                    self.transport.button(*button, false).await?;
                    self.state.lock().await.button_up(*button);
                }
                "wlr_virtual_pointer"
            }
            InputAction::ButtonDown { button, bounds, .. } => {
                if !caps.virtual_pointer {
                    return Err(InputError::DeviceUnavailable(
                        "wlr-virtual-pointer is not bound".to_string(),
                    ));
                }
                let (cx, cy) = bounds_center(bounds);
                self.transport.move_pointer(cx, cy).await?;
                self.state.lock().await.button_down(*button);
                if let Err(err) = self.transport.button(*button, true).await {
                    self.state.lock().await.button_up(*button);
                    return Err(err);
                }
                "wlr_virtual_pointer"
            }
            InputAction::ButtonUp { button } => {
                if !caps.virtual_pointer {
                    return Err(InputError::DeviceUnavailable(
                        "wlr-virtual-pointer is not bound".to_string(),
                    ));
                }
                self.transport.button(*button, false).await?;
                self.state.lock().await.button_up(*button);
                "wlr_virtual_pointer"
            }
            InputAction::Scroll { dx, dy } => {
                if !caps.virtual_pointer {
                    return Err(InputError::DeviceUnavailable(
                        "wlr-virtual-pointer is not bound".to_string(),
                    ));
                }
                self.transport.scroll(*dx, *dy).await?;
                "wlr_virtual_pointer"
            }
            InputAction::KeyPress {
                keysym,
                modifiers,
                repeat,
            } => {
                if !caps.virtual_keyboard {
                    return Err(InputError::DeviceUnavailable(
                        "zwp-virtual-keyboard is not bound".to_string(),
                    ));
                }
                for m in modifiers {
                    self.state.lock().await.modifier_down(*m);
                    self.transport.keysym(m.keysym(), true).await?;
                }
                for _ in 0..*repeat {
                    self.state.lock().await.key_down(*keysym);
                    self.transport.keysym(*keysym, true).await?;
                    self.transport.keysym(*keysym, false).await?;
                    self.state.lock().await.key_up(*keysym);
                }
                for m in modifiers.iter().rev() {
                    self.transport.keysym(m.keysym(), false).await?;
                    self.state.lock().await.modifier_up(*m);
                }
                "zwp_virtual_keyboard"
            }
            InputAction::KeyDown { keysym } => {
                if !caps.virtual_keyboard {
                    return Err(InputError::DeviceUnavailable(
                        "zwp-virtual-keyboard is not bound".to_string(),
                    ));
                }
                self.state.lock().await.key_down(*keysym);
                if let Err(err) = self.transport.keysym(*keysym, true).await {
                    self.state.lock().await.key_up(*keysym);
                    return Err(err);
                }
                "zwp_virtual_keyboard"
            }
            InputAction::KeyUp { keysym } => {
                if !caps.virtual_keyboard {
                    return Err(InputError::DeviceUnavailable(
                        "zwp-virtual-keyboard is not bound".to_string(),
                    ));
                }
                self.transport.keysym(*keysym, false).await?;
                self.state.lock().await.key_up(*keysym);
                "zwp_virtual_keyboard"
            }
            InputAction::TypeText { text } => {
                if !caps.virtual_keyboard {
                    return Err(InputError::DeviceUnavailable(
                        "zwp-virtual-keyboard is not bound".to_string(),
                    ));
                }
                self.transport.type_text(text.clone()).await?;
                "zwp_virtual_keyboard"
            }
        };

        Ok(InputActionResult {
            sent: true,
            method: method.to_string(),
            latency_ms: start.elapsed().as_millis() as u64,
        })
    }

    /// Releases every key, modifier, and button currently held on this seat.
    pub async fn release_all(&self) {
        let releases = self.state.lock().await.drain_releases();
        for ev in releases {
            let _ = match ev {
                KeyEvent::KeyUp(keysym) => self.transport.keysym(keysym, false).await,
                KeyEvent::ModifierUp(m) => self.transport.keysym(m.keysym(), false).await,
                KeyEvent::ButtonUp(btn) => self.transport.button(btn, false).await,
            };
        }
    }
}

pub(crate) fn bounds_center(bounds: &ui_introspection::Rect) -> (f64, f64) {
    (
        bounds.x + bounds.width / 2.0,
        bounds.y + bounds.height / 2.0,
    )
}
