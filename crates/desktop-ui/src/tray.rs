use crate::app_state::{request_resume, request_stop, show_window, AppState};
use crate::brand;
use crate::lifecycle::{tray_enabled, LifecycleCommand};
use crate::status::{StatusView, Tone, VisualState};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

const RED_LOGO: &[u8] = include_bytes!("../../../assets/logo.png");
const BLUE_LOGO: &[u8] = include_bytes!("../../../assets/logo_blue.png");
const GREY: [u8; 3] = [154, 154, 160];

pub struct TrayHandles {
    open: MenuItem<Wry>,
    stop: MenuItem<Wry>,
    resume: MenuItem<Wry>,
    quit: MenuItem<Wry>,
}

pub fn setup(app: &AppHandle) {
    if let Err(error) = build(app) {
        eprintln!("[automatron-ui] tray icon unavailable: {error}");
    }
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Automatron", true, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", "Stop agent", true, None::<&str>)?;
    let resume = MenuItem::with_id(app, "resume", "Resume agent", false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &stop, &resume, &separator, &quit])?;

    let icon = icon_for(VisualState::Idle)
        .ok_or_else(|| tauri::Error::AssetNotFound("tray icon could not be derived".to_string()))?;

    TrayIconBuilder::with_id("main")
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(true)
        .tooltip(brand::tooltip(VisualState::Idle, None))
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_window(app),
            "stop" => {
                if let Err(error) = request_stop(app) {
                    eprintln!("[automatron-ui] stop failed: {error}");
                }
            }
            "resume" => {
                if let Err(error) = request_resume(app) {
                    eprintln!("[automatron-ui] resume failed: {error}");
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;

    let state = app.state::<AppState>();
    let mut slot = state
        .tray
        .lock()
        .map_err(|_| tauri::Error::AssetNotFound("tray lock poisoned".to_string()))?;
    *slot = Some(TrayHandles {
        open,
        stop,
        resume,
        quit,
    });
    Ok(())
}

pub fn update(app: &AppHandle, view: &StatusView) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let Some(tray) = app.tray_by_id("main") else {
        return;
    };
    if let Some(icon) = icon_for(view.state) {
        let _ = tray.set_icon(Some(icon));
    }
    let _ = tray.set_tooltip(Some(brand::tooltip(view.state, view.detail.as_deref())));

    let Ok(handles) = state.tray.lock() else {
        return;
    };
    if let Some(handles) = handles.as_ref() {
        let _ = handles.open.set_enabled(true);
        let _ = handles
            .stop
            .set_enabled(tray_enabled(view.state, LifecycleCommand::Stop));
        let _ = handles
            .resume
            .set_enabled(tray_enabled(view.state, LifecycleCommand::Resume));
        let _ = handles.quit.set_enabled(true);
    }
}

fn icon_for(state: VisualState) -> Option<Image<'static>> {
    let (source, tint) = match state.tone() {
        Tone::Red => (RED_LOGO, None),
        Tone::Blue => (BLUE_LOGO, None),
        Tone::Grey => (RED_LOGO, Some(GREY)),
    };
    let png = brand::tray_icon(source, 32, tint).ok()?;
    Image::from_bytes(&png).ok()
}
