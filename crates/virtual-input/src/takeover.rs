//! Explicit takeover backend using an `evdev` uinput absolute tablet.
//!
//! Rules enforced here (`modules/virtual-input.md`):
//! - Absolute positioning only (never relative motion).
//! - Opens `/dev/uinput` **lazily** on the first takeover event and closes it
//!   immediately via [`TakeoverController::close`] when the task ends.
//! - Rejects any request whose [`CoordSpace`] does not match the takeover
//!   seat's [`CoordSpace`] with [`InputError::CoordinateSpaceMismatch`].
//! - Tracks pressed keys/modifiers/buttons and releases them on stop.

use crate::agent_seat::bounds_center;
use crate::keys::{KeyEvent, ModifierState, MouseButton};
use crate::{InputAction, InputActionResult, InputError, InputRequest};
use std::future::Future;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::Mutex;
use ui_introspection::{CoordSpace, Rect};

/// Integer absolute coordinate emitted to the uinput tablet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbsolutePoint {
    /// Absolute X axis value in `[0, spec.abs_max_x]`.
    pub x: i32,
    /// Absolute Y axis value in `[0, spec.abs_max_y]`.
    pub y: i32,
}

/// Resolution of the virtual uinput absolute tablet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabletSpec {
    /// Maximum X value (inclusive).
    pub abs_max_x: i32,
    /// Maximum Y value (inclusive).
    pub abs_max_y: i32,
}

impl Default for TabletSpec {
    fn default() -> Self {
        Self {
            abs_max_x: 32767,
            abs_max_y: 32767,
        }
    }
}

/// Maps the center of `bounds` in `coord_space` into the tablet's absolute
/// integer range.
pub fn map_to_absolute(bounds: &Rect, coord_space: &CoordSpace, spec: TabletSpec) -> AbsolutePoint {
    let (cx, cy) = bounds_center(bounds);
    let total_w = coord_space.bounds.width.max(1.0);
    let total_h = coord_space.bounds.height.max(1.0);
    let rel_x = ((cx - coord_space.bounds.x) / total_w).clamp(0.0, 1.0);
    let rel_y = ((cy - coord_space.bounds.y) / total_h).clamp(0.0, 1.0);
    AbsolutePoint {
        x: (rel_x * spec.abs_max_x as f64).round() as i32,
        y: (rel_y * spec.abs_max_y as f64).round() as i32,
    }
}

/// Device seam for the lazy `/dev/uinput` absolute tablet.
///
/// The real `evdev::uinput::VirtualDevice` implementation plugs in here behind
/// the `evdev-takeover` feature; tests supply an in-memory mock.
pub trait TakeoverDevice: Send + Sync + 'static {
    /// Opens the uinput device lazily.
    fn open(&self) -> impl Future<Output = Result<(), InputError>> + Send;

    /// Closes the uinput device (called when takeover ends or stays idle).
    fn close(&self) -> impl Future<Output = ()> + Send;

    /// Whether the uinput device is currently open.
    fn is_open(&self) -> impl Future<Output = bool> + Send;

    /// Moves the absolute pointer to `point`.
    fn move_abs(&self, point: AbsolutePoint)
        -> impl Future<Output = Result<(), InputError>> + Send;

    /// Presses or releases a mouse button.
    fn button(
        &self,
        button: MouseButton,
        pressed: bool,
    ) -> impl Future<Output = Result<(), InputError>> + Send;

    /// Presses or releases a keysym.
    fn keysym(
        &self,
        keysym: u32,
        pressed: bool,
    ) -> impl Future<Output = Result<(), InputError>> + Send;

    /// Sends UTF-8 text entry.
    fn type_text(&self, text: String) -> impl Future<Output = Result<(), InputError>> + Send;
}

trait DynTakeoverDevice: Send + Sync + 'static {
    fn open<'a>(
        &'a self,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>>;
    fn close<'a>(&'a self) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + 'a>>;
    fn is_open<'a>(&'a self) -> std::pin::Pin<Box<dyn Future<Output = bool> + Send + 'a>>;
    fn move_abs<'a>(
        &'a self,
        point: AbsolutePoint,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>>;
    fn button<'a>(
        &'a self,
        button: MouseButton,
        pressed: bool,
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

impl<T: TakeoverDevice> DynTakeoverDevice for T {
    fn open<'a>(
        &'a self,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>> {
        Box::pin(self.open())
    }
    fn close<'a>(&'a self) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(self.close())
    }
    fn is_open<'a>(&'a self) -> std::pin::Pin<Box<dyn Future<Output = bool> + Send + 'a>> {
        Box::pin(self.is_open())
    }
    fn move_abs<'a>(
        &'a self,
        point: AbsolutePoint,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>> {
        Box::pin(self.move_abs(point))
    }
    fn button<'a>(
        &'a self,
        button: MouseButton,
        pressed: bool,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<(), InputError>> + Send + 'a>> {
        Box::pin(self.button(button, pressed))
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

/// Fallback device used when `/dev/uinput` is absent or permission is denied.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnavailableTakeoverDevice;

impl TakeoverDevice for UnavailableTakeoverDevice {
    async fn open(&self) -> Result<(), InputError> {
        Err(InputError::DeviceUnavailable(
            "/dev/uinput is unavailable (check udev group permissions)".to_string(),
        ))
    }

    async fn close(&self) {}

    async fn is_open(&self) -> bool {
        false
    }

    async fn move_abs(&self, _point: AbsolutePoint) -> Result<(), InputError> {
        Err(InputError::DeviceUnavailable(
            "/dev/uinput is unavailable".to_string(),
        ))
    }

    async fn button(&self, _button: MouseButton, _pressed: bool) -> Result<(), InputError> {
        Err(InputError::DeviceUnavailable(
            "/dev/uinput is unavailable".to_string(),
        ))
    }

    async fn keysym(&self, _keysym: u32, _pressed: bool) -> Result<(), InputError> {
        Err(InputError::DeviceUnavailable(
            "/dev/uinput is unavailable".to_string(),
        ))
    }

    async fn type_text(&self, _text: String) -> Result<(), InputError> {
        Err(InputError::DeviceUnavailable(
            "/dev/uinput is unavailable".to_string(),
        ))
    }
}

/// Manages the user-seat takeover uinput tablet lazily.
pub struct TakeoverController {
    coord_space: CoordSpace,
    spec: TabletSpec,
    device: Arc<dyn DynTakeoverDevice>,
    state: Arc<Mutex<ModifierState>>,
}

impl TakeoverController {
    /// Creates a new `TakeoverController` with the default tablet resolution.
    pub fn new<D: TakeoverDevice>(coord_space: CoordSpace, device: D) -> Self {
        Self::with_spec(coord_space, TabletSpec::default(), device)
    }

    /// Creates a new `TakeoverController` with an explicit [`TabletSpec`].
    pub fn with_spec<D: TakeoverDevice>(
        coord_space: CoordSpace,
        spec: TabletSpec,
        device: D,
    ) -> Self {
        Self {
            coord_space,
            spec,
            device: Arc::new(device),
            state: Arc::new(Mutex::new(ModifierState::new())),
        }
    }

    /// Returns whether the takeover device is currently open.
    pub async fn is_open(&self) -> bool {
        self.device.is_open().await
    }

    /// Number of keys, modifiers, and buttons currently held in takeover mode.
    pub async fn pressed_count(&self) -> usize {
        self.state.lock().await.pressed_count()
    }

    /// Releases any held input and closes the uinput tablet.
    pub async fn close(&self) {
        self.release_all().await;
        self.device.close().await;
    }

    /// Executes a single takeover request, lazily opening `/dev/uinput`.
    pub async fn execute(&self, req: &InputRequest) -> Result<InputActionResult, InputError> {
        let start = Instant::now();

        if let Some(cs) = req.coord_space() {
            if *cs != self.coord_space {
                return Err(InputError::CoordinateSpaceMismatch(format!(
                    "request origin `{}`/scale {} does not match takeover seat origin `{}`/scale {}",
                    cs.origin, cs.scale, self.coord_space.origin, self.coord_space.scale
                )));
            }
        }

        if !self.device.is_open().await {
            self.device.open().await?;
        }

        match &req.args {
            InputAction::MoveToBounds { bounds, .. } => {
                let pt = map_to_absolute(bounds, &self.coord_space, self.spec);
                self.device.move_abs(pt).await?;
            }
            InputAction::Click {
                button,
                bounds,
                click_count,
                ..
            } => {
                let pt = map_to_absolute(bounds, &self.coord_space, self.spec);
                self.device.move_abs(pt).await?;
                for _ in 0..*click_count {
                    self.state.lock().await.button_down(*button);
                    self.device.button(*button, true).await?;
                    self.device.button(*button, false).await?;
                    self.state.lock().await.button_up(*button);
                }
            }
            InputAction::ButtonDown { button, bounds, .. } => {
                let pt = map_to_absolute(bounds, &self.coord_space, self.spec);
                self.device.move_abs(pt).await?;
                self.state.lock().await.button_down(*button);
                if let Err(err) = self.device.button(*button, true).await {
                    self.state.lock().await.button_up(*button);
                    return Err(err);
                }
            }
            InputAction::ButtonUp { button } => {
                self.device.button(*button, false).await?;
                self.state.lock().await.button_up(*button);
            }
            InputAction::Scroll { .. } => {
                return Err(InputError::InvalidRequest(
                    "scroll is not supported on the absolute takeover tablet".to_string(),
                ));
            }
            InputAction::KeyPress {
                keysym,
                modifiers,
                repeat,
            } => {
                for m in modifiers {
                    self.state.lock().await.modifier_down(*m);
                    self.device.keysym(m.keysym(), true).await?;
                }
                for _ in 0..*repeat {
                    self.state.lock().await.key_down(*keysym);
                    self.device.keysym(*keysym, true).await?;
                    self.device.keysym(*keysym, false).await?;
                    self.state.lock().await.key_up(*keysym);
                }
                for m in modifiers.iter().rev() {
                    self.device.keysym(m.keysym(), false).await?;
                    self.state.lock().await.modifier_up(*m);
                }
            }
            InputAction::KeyDown { keysym } => {
                self.state.lock().await.key_down(*keysym);
                if let Err(err) = self.device.keysym(*keysym, true).await {
                    self.state.lock().await.key_up(*keysym);
                    return Err(err);
                }
            }
            InputAction::KeyUp { keysym } => {
                self.device.keysym(*keysym, false).await?;
                self.state.lock().await.key_up(*keysym);
            }
            InputAction::TypeText { text } => {
                self.device.type_text(text.clone()).await?;
            }
        }

        Ok(InputActionResult {
            sent: true,
            method: "evdev_uinput_tablet".to_string(),
            latency_ms: start.elapsed().as_millis() as u64,
        })
    }

    /// Releases every key, modifier, and button currently held in takeover mode.
    pub async fn release_all(&self) {
        let releases = self.state.lock().await.drain_releases();
        if !self.device.is_open().await {
            return;
        }
        for ev in releases {
            let _ = match ev {
                KeyEvent::KeyUp(keysym) => self.device.keysym(keysym, false).await,
                KeyEvent::ModifierUp(m) => self.device.keysym(m.keysym(), false).await,
                KeyEvent::ButtonUp(btn) => self.device.button(btn, false).await,
            };
        }
    }
}
