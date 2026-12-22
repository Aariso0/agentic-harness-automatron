use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, Notify};
use ui_introspection::{CoordSpace, DisplayRect, Origin, Rect};
use virtual_input::{
    map_to_absolute, AbsolutePoint, AgentSeat, AgentSeatCapabilities, AgentSeatTransport,
    InputAction, InputEngine, InputError, InputRequest, Modifier, MouseButton, SessionTarget,
    TabletSpec, TakeoverController, TakeoverDevice, UnavailableAgentSeat,
    UnavailableTakeoverDevice,
};

fn default_space() -> CoordSpace {
    CoordSpace::new(
        Origin::PhysicalPx,
        1.0,
        DisplayRect::new(0.0, 0.0, 1920.0, 1080.0),
        Rect::new(0.0, 0.0, 1920.0, 1080.0),
    )
}

fn scaled_space() -> CoordSpace {
    CoordSpace::new(
        Origin::TopLeft,
        2.0,
        DisplayRect::new(0.0, 0.0, 1920.0, 1080.0),
        Rect::new(0.0, 0.0, 1920.0, 1080.0),
    )
}

#[derive(Clone)]
struct MockAgentTransport {
    caps: AgentSeatCapabilities,
    events: Arc<Mutex<Vec<String>>>,
    pointer_calls: Arc<AtomicUsize>,
    fail_with: Arc<Mutex<Option<InputError>>>,
    delay: Option<Duration>,
    started: Option<Arc<Notify>>,
}

impl MockAgentTransport {
    fn new(caps: AgentSeatCapabilities) -> Self {
        Self {
            caps,
            events: Arc::new(Mutex::new(Vec::new())),
            pointer_calls: Arc::new(AtomicUsize::new(0)),
            fail_with: Arc::new(Mutex::new(None)),
            delay: None,
            started: None,
        }
    }

    async fn check_injected_error(&self) -> Result<(), InputError> {
        if let Some(started) = &self.started {
            started.notify_waiters();
        }
        if let Some(delay) = self.delay {
            tokio::time::sleep(delay).await;
        }
        if let Some(err) = self.fail_with.lock().await.clone() {
            return Err(err);
        }
        Ok(())
    }
}

impl AgentSeatTransport for MockAgentTransport {
    fn capabilities(&self) -> AgentSeatCapabilities {
        self.caps
    }

    async fn move_pointer(&self, x: f64, y: f64) -> Result<(), InputError> {
        self.check_injected_error().await?;
        self.pointer_calls.fetch_add(1, Ordering::Relaxed);
        self.events.lock().await.push(format!("move:{x},{y}"));
        Ok(())
    }

    async fn button(&self, button: MouseButton, pressed: bool) -> Result<(), InputError> {
        self.check_injected_error().await?;
        self.events
            .lock()
            .await
            .push(format!("btn:{button:?}:{pressed}"));
        Ok(())
    }

    async fn scroll(&self, dx: f64, dy: f64) -> Result<(), InputError> {
        self.check_injected_error().await?;
        self.events.lock().await.push(format!("scroll:{dx},{dy}"));
        Ok(())
    }

    async fn keysym(&self, keysym: u32, pressed: bool) -> Result<(), InputError> {
        self.check_injected_error().await?;
        self.events
            .lock()
            .await
            .push(format!("key:0x{keysym:x}:{pressed}"));
        Ok(())
    }

    async fn type_text(&self, text: String) -> Result<(), InputError> {
        self.check_injected_error().await?;
        self.events.lock().await.push(format!("text:{text}"));
        Ok(())
    }
}

#[derive(Clone, Default)]
struct MockTakeoverDevice {
    open: Arc<AtomicBool>,
    open_calls: Arc<AtomicUsize>,
    events: Arc<Mutex<Vec<String>>>,
    fail_on_open: Arc<AtomicBool>,
}

impl TakeoverDevice for MockTakeoverDevice {
    async fn open(&self) -> Result<(), InputError> {
        self.open_calls.fetch_add(1, Ordering::Relaxed);
        if self.fail_on_open.load(Ordering::Acquire) {
            return Err(InputError::DeviceUnavailable(
                "simulated /dev/uinput loss".to_string(),
            ));
        }
        self.open.store(true, Ordering::Release);
        Ok(())
    }

    async fn close(&self) {
        self.open.store(false, Ordering::Release);
    }

    async fn is_open(&self) -> bool {
        self.open.load(Ordering::Acquire)
    }

    async fn move_abs(&self, point: AbsolutePoint) -> Result<(), InputError> {
        if !self.open.load(Ordering::Acquire) {
            return Err(InputError::DeviceUnavailable("device closed".to_string()));
        }
        self.events
            .lock()
            .await
            .push(format!("abs:{},{}", point.x, point.y));
        Ok(())
    }

    async fn button(&self, button: MouseButton, pressed: bool) -> Result<(), InputError> {
        self.events
            .lock()
            .await
            .push(format!("takeover_btn:{button:?}:{pressed}"));
        Ok(())
    }

    async fn keysym(&self, keysym: u32, pressed: bool) -> Result<(), InputError> {
        self.events
            .lock()
            .await
            .push(format!("takeover_key:0x{keysym:x}:{pressed}"));
        Ok(())
    }

    async fn type_text(&self, text: String) -> Result<(), InputError> {
        self.events
            .lock()
            .await
            .push(format!("takeover_text:{text}"));
        Ok(())
    }
}

fn click_req(session: SessionTarget, coord_space: CoordSpace) -> InputRequest {
    InputRequest {
        session,
        target: "node-1".to_string(),
        action: "click".to_string(),
        args: InputAction::Click {
            button: MouseButton::Left,
            bounds: Rect::new(100.0, 200.0, 40.0, 20.0),
            coord_space,
            click_count: 1,
        },
    }
}

/// 1. Queue drain on `stop` + release all held keys, modifiers, and buttons.
#[tokio::test]
async fn queue_drains_on_stop_and_releases_held_inputs() {
    let mut agent_mock = MockAgentTransport::new(AgentSeatCapabilities::FULL);
    let started = Arc::new(Notify::new());
    agent_mock.started = Some(Arc::clone(&started));
    let events = Arc::clone(&agent_mock.events);

    let engine = Arc::new(InputEngine::new(
        AgentSeat::new(default_space(), agent_mock.clone()),
        TakeoverController::new(default_space(), MockTakeoverDevice::default()),
    ));

    // Hold Ctrl + 'a' + Left button.
    engine
        .enqueue(InputRequest {
            session: SessionTarget::AgentDesktop,
            target: "node-1".to_string(),
            action: "key_down".to_string(),
            args: InputAction::KeyDown {
                keysym: Modifier::Ctrl.keysym(),
            },
        })
        .await
        .expect("ctrl down");
    engine
        .enqueue(InputRequest {
            session: SessionTarget::AgentDesktop,
            target: "node-1".to_string(),
            action: "key_down".to_string(),
            args: InputAction::KeyDown { keysym: 0x0061 },
        })
        .await
        .expect("a down");
    engine
        .enqueue(InputRequest {
            session: SessionTarget::AgentDesktop,
            target: "node-1".to_string(),
            action: "button_down".to_string(),
            args: InputAction::ButtonDown {
                button: MouseButton::Left,
                bounds: Rect::new(10.0, 10.0, 20.0, 20.0),
                coord_space: default_space(),
            },
        })
        .await
        .expect("btn down");

    assert_eq!(engine.status().await.pressed_count, 3);

    // Enqueue a batch behind a stop.
    let engine_stop = Arc::clone(&engine);
    let drained = engine_stop.stop().await;
    assert_eq!(drained, 0);
    assert!(engine.status().await.stopped);
    assert_eq!(engine.status().await.pressed_count, 0);

    // New requests while stopped fail immediately with Cancelled.
    let res = engine
        .enqueue(click_req(SessionTarget::AgentDesktop, default_space()))
        .await;
    assert!(matches!(res, Err(InputError::Cancelled(_))));

    let log = events.lock().await.clone();
    assert!(log.contains(&"key:0xffe3:false".to_string()));
    assert!(log.contains(&"key:0x61:false".to_string()));
    assert!(log.contains(&"btn:Left:false".to_string()));
}

/// 2. Pointer isolation: agent mode never touches takeover/host seat.
#[tokio::test]
async fn pointer_isolation_keeps_agent_and_takeover_separate() {
    let agent_mock = MockAgentTransport::new(AgentSeatCapabilities::FULL);
    let takeover_mock = MockTakeoverDevice::default();

    let engine = InputEngine::new(
        AgentSeat::new(default_space(), agent_mock.clone()),
        TakeoverController::new(default_space(), takeover_mock.clone()),
    );

    let res = engine
        .enqueue(click_req(SessionTarget::AgentDesktop, default_space()))
        .await
        .expect("agent click");
    assert!(res.sent);
    assert_eq!(res.method, "wlr_virtual_pointer");

    // Takeover device must remain completely untouched and closed.
    assert_eq!(takeover_mock.open_calls.load(Ordering::Relaxed), 0);
    assert!(!takeover_mock.is_open().await);
    assert_eq!(agent_mock.pointer_calls.load(Ordering::Relaxed), 1);

    // Takeover opens lazily only on an explicit takeover request.
    let takeover_res = engine
        .enqueue(click_req(SessionTarget::Takeover, default_space()))
        .await
        .expect("takeover click");
    assert!(takeover_res.sent);
    assert_eq!(takeover_res.method, "evdev_uinput_tablet");
    assert_eq!(takeover_mock.open_calls.load(Ordering::Relaxed), 1);
    assert!(takeover_mock.is_open().await);

    // Verify exact absolute coordinate mapping (center of [100, 200, 40, 20] = (120, 210)).
    let expected = map_to_absolute(
        &Rect::new(100.0, 200.0, 40.0, 20.0),
        &default_space(),
        TabletSpec::default(),
    );
    let takeover_events = takeover_mock.events.lock().await;
    assert_eq!(
        takeover_events.first().map(String::as_str),
        Some(format!("abs:{},{}", expected.x, expected.y).as_str())
    );
    drop(takeover_events);

    // Stopping the engine must close the takeover uinput tablet (never left open while idle).
    engine.stop().await;
    assert!(!takeover_mock.is_open().await);
    assert!(!engine.status().await.takeover_device_open);
}

/// 3. Coordinate-space mismatch is a hard error on both seats.
#[tokio::test]
async fn coord_space_mismatch_is_rejected() {
    let engine = InputEngine::new(
        AgentSeat::new(
            default_space(),
            MockAgentTransport::new(AgentSeatCapabilities::FULL),
        ),
        TakeoverController::new(default_space(), MockTakeoverDevice::default()),
    );

    let agent_err = engine
        .enqueue(click_req(SessionTarget::AgentDesktop, scaled_space()))
        .await;
    assert!(matches!(
        agent_err,
        Err(InputError::CoordinateSpaceMismatch(_))
    ));

    let takeover_err = engine
        .enqueue(click_req(SessionTarget::Takeover, scaled_space()))
        .await;
    assert!(matches!(
        takeover_err,
        Err(InputError::CoordinateSpaceMismatch(_))
    ));
}

/// 4. Device loss and missing protocols return `DeviceUnavailable` and report in `status()`.
#[tokio::test]
async fn device_loss_reports_unavailable_and_read_only() {
    let engine = InputEngine::new(
        AgentSeat::new(default_space(), UnavailableAgentSeat),
        TakeoverController::new(default_space(), UnavailableTakeoverDevice),
    );

    let status = engine.status().await;
    assert!(status.agent_read_only);
    assert_eq!(
        status.missing_agent_protocols,
        vec![
            "wlr-virtual-pointer".to_string(),
            "zwp-virtual-keyboard".to_string(),
        ]
    );

    let agent_err = engine
        .enqueue(click_req(SessionTarget::AgentDesktop, default_space()))
        .await;
    assert!(matches!(agent_err, Err(InputError::DeviceUnavailable(_))));

    let takeover_err = engine
        .enqueue(click_req(SessionTarget::Takeover, default_space()))
        .await;
    assert!(matches!(
        takeover_err,
        Err(InputError::DeviceUnavailable(_))
    ));
}

/// 5. Key-repeat emits repeated press/release pairs wrapped in modifiers.
#[tokio::test]
async fn key_repeat_wraps_modifiers_cleanly() {
    let agent_mock = MockAgentTransport::new(AgentSeatCapabilities::FULL);
    let events = Arc::clone(&agent_mock.events);

    let engine = InputEngine::new(
        AgentSeat::new(default_space(), agent_mock),
        TakeoverController::new(default_space(), MockTakeoverDevice::default()),
    );

    let res = engine
        .enqueue(InputRequest {
            session: SessionTarget::AgentDesktop,
            target: "editor".to_string(),
            action: "key_press".to_string(),
            args: InputAction::KeyPress {
                keysym: 0xff08, // XK_BackSpace
                modifiers: vec![Modifier::Ctrl],
                repeat: 3,
            },
        })
        .await
        .expect("key repeat");
    assert!(res.sent);
    assert_eq!(res.method, "zwp_virtual_keyboard");
    assert_eq!(engine.status().await.pressed_count, 0);

    let log = events.lock().await.clone();
    assert_eq!(
        log,
        vec![
            "key:0xffe3:true",
            "key:0xff08:true",
            "key:0xff08:false",
            "key:0xff08:true",
            "key:0xff08:false",
            "key:0xff08:true",
            "key:0xff08:false",
            "key:0xffe3:false",
        ]
    );
}

/// 6. Per-event deadline expires with `Timeout` and cancels the remaining batch.
#[tokio::test]
async fn event_timeout_cancels_remaining_batch() {
    let mut slow_mock = MockAgentTransport::new(AgentSeatCapabilities::FULL);
    slow_mock.delay = Some(Duration::from_millis(120));

    let engine = Arc::new(InputEngine::with_config(
        AgentSeat::new(default_space(), slow_mock),
        TakeoverController::new(default_space(), MockTakeoverDevice::default()),
        16,
        Duration::from_millis(40),
    ));

    let e1 = Arc::clone(&engine);
    let e2 = Arc::clone(&engine);
    let t1 = tokio::spawn(async move {
        e1.enqueue(click_req(SessionTarget::AgentDesktop, default_space()))
            .await
    });
    let t2 = tokio::spawn(async move {
        e2.enqueue(click_req(SessionTarget::AgentDesktop, default_space()))
            .await
    });

    let (r1, r2) = tokio::join!(t1, t2);
    let results = vec![r1.expect("join1"), r2.expect("join2")];
    assert!(results
        .iter()
        .any(|r| matches!(r, Err(InputError::Timeout(40)))));
    assert!(results.iter().any(|r| matches!(
        r,
        Err(InputError::Cancelled(_)) | Err(InputError::Timeout(40))
    )));
}
