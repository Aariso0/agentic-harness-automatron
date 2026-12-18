use crate::client::{ClientEvent, ClientHandle};
use crate::consent::ConsentQueue;
use crate::llm::{self, LlmSettingsView, LlmState, Provider};
use crate::protocol::{HarnessEvent, Scope, UiCommand};
use crate::status::{StatusModel, StatusView, VisualState};
use crate::tray;
use crate::web::{self, ConsentList, IconSet, ReadyPayload};
use serde::Serialize;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};

pub struct AppState {
    pub client: Mutex<Option<ClientHandle>>,
    pub status: Mutex<StatusModel>,
    pub consents: Mutex<ConsentQueue>,
    pub icons: IconSet,
    pub tray: Mutex<Option<tray::TrayHandles>>,
    pub llm: Mutex<LlmState>,
}

impl AppState {
    pub fn new(client: ClientHandle) -> Self {
        Self {
            client: Mutex::new(Some(client)),
            status: Mutex::new(StatusModel::default()),
            consents: Mutex::new(ConsentQueue::default()),
            icons: web::icons(),
            tray: Mutex::new(None),
            llm: Mutex::new(LlmState::load()),
        }
    }

    fn send(&self, command: UiCommand) -> Result<(), String> {
        let guard = self.client.lock().map_err(|_| "client lock poisoned")?;
        let client = guard.as_ref().ok_or("harness client is not running")?;
        client.send(command).map_err(|error| error.to_string())
    }
}

#[derive(Clone, Debug, Serialize)]
struct ControlView {
    stopped: bool,
    connected: bool,
}

fn control_view(state: &AppState) -> ControlView {
    let status = state.status.lock().map(|status| status.state());
    let state = match status {
        Ok(state) => state,
        Err(_) => VisualState::Offline,
    };
    ControlView {
        stopped: state == VisualState::Stopped,
        connected: state != VisualState::Offline,
    }
}

fn publish_control(app: &AppHandle, state: &AppState) {
    let _ = app.emit("harness://control", control_view(state));
}

pub fn publish_view(app: &AppHandle, view: &StatusView) {
    let _ = app.emit("harness://status", view);
    tray::update(app, view);
    if let Some(state) = app.try_state::<AppState>() {
        publish_control(app, &state);
    }
}

pub fn publish_consents(app: &AppHandle, state: &AppState) {
    let list = match state.consents.lock() {
        Ok(queue) => ConsentList {
            requests: queue.drafts().iter().map(web::consent_view).collect(),
        },
        Err(_) => ConsentList {
            requests: Vec::new(),
        },
    };
    let _ = app.emit("harness://consent", list);
}

fn current_view(state: &AppState) -> StatusView {
    match state.status.lock() {
        Ok(status) => status.view(),
        Err(_) => StatusModel::default().view(),
    }
}

fn update_status(app: &AppHandle, state: &AppState, update: impl FnOnce(&mut StatusModel)) {
    let view = match state.status.lock() {
        Ok(mut status) => {
            update(&mut status);
            status.view()
        }
        Err(_) => return,
    };
    publish_view(app, &view);
}

pub fn handle_client_event(app: &AppHandle, event: ClientEvent) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    match event {
        ClientEvent::Connected => {
            update_status(app, &state, StatusModel::set_connected);
        }
        ClientEvent::Disconnected => {
            update_status(app, &state, StatusModel::set_disconnected);
        }
        ClientEvent::SpawnFailed(message) => {
            update_status(app, &state, |status| {
                status.set_note(format!("Harness offline: {message}"));
            });
        }
        ClientEvent::Daemon(event) => {
            let consent = match &event {
                HarnessEvent::ConsentRequest(request) => Some(request.clone()),
                _ => None,
            };
            update_status(app, &state, |status| status.apply(&event));
            if let Some(request) = consent {
                let queued = state
                    .consents
                    .lock()
                    .map(|mut queue| queue.push(request))
                    .unwrap_or(false);
                if queued {
                    publish_consents(app, &state);
                }
            } else {
                let _ = app.emit("harness://event", &event);
            }
        }
    }
}

pub fn start_bridge(app: AppHandle) {
    let receiver = app
        .state::<AppState>()
        .client
        .lock()
        .ok()
        .and_then(|client| client.as_ref().map(ClientHandle::event_receiver));
    let Some(receiver) = receiver else {
        return;
    };
    std::thread::spawn(move || loop {
        let event = match receiver.lock() {
            Ok(guard) => guard.recv(),
            Err(_) => break,
        };
        match event {
            Ok(event) => handle_client_event(&app, event),
            Err(_) => break,
        }
    });
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("palette") {
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit("harness://focus", ());
    }
}

pub fn toggle_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("palette") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
        } else {
            show_window(app);
        }
    }
}

pub fn request_stop(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    if current_view(&state).state == VisualState::Offline {
        return Err("harness offline".to_string());
    }
    state.send(UiCommand::Kill)?;
    update_status(app, &state, StatusModel::mark_stopped);
    Ok(())
}

pub fn request_resume(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    state.send(UiCommand::Resume)?;
    update_status(app, &state, StatusModel::mark_resumed);
    Ok(())
}

#[tauri::command]
pub fn submit_prompt(state: State<'_, AppState>, text: String) -> Result<(), String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("prompt is empty".to_string());
    }
    let status = state.status.lock().map_err(|_| "status lock poisoned")?;
    if !status.state().accepts_prompts() {
        return Err(format!(
            "agent is {}",
            status.state().label().to_lowercase()
        ));
    }
    drop(status);
    state.send(UiCommand::PromptSubmit { text })
}

#[tauri::command]
pub fn llm_settings(state: State<'_, AppState>) -> LlmSettingsView {
    state
        .llm
        .lock()
        .map(|llm| llm.view())
        .unwrap_or_else(|_| LlmState::default().view())
}

#[tauri::command]
pub fn save_llm_settings(
    state: State<'_, AppState>,
    provider: String,
    model: Option<String>,
    api_key: String,
    base_url: Option<String>,
) -> Result<LlmSettingsView, String> {
    let provider = Provider::parse(&provider).ok_or("unknown provider")?;
    let mut llm = state.llm.lock().map_err(|_| "settings lock poisoned")?;
    llm.save(
        provider,
        model.as_deref().unwrap_or_default(),
        &api_key,
        base_url.as_deref().unwrap_or_default(),
    )
}

#[tauri::command]
pub fn clear_llm_settings(state: State<'_, AppState>) -> Result<LlmSettingsView, String> {
    let mut llm = state.llm.lock().map_err(|_| "settings lock poisoned")?;
    llm.clear()
}

#[tauri::command]
pub async fn chat_prompt(state: State<'_, AppState>, text: String) -> Result<String, String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("prompt is empty".to_string());
    }
    let settings = {
        let llm = state.llm.lock().map_err(|_| "settings lock poisoned")?;
        llm.settings().ok_or("no model configured")?
    };
    llm::complete(&settings, &text).await
}

#[tauri::command]
pub fn answer_consent(
    app: AppHandle,
    state: State<'_, AppState>,
    request_id: String,
    approved: bool,
    scope: String,
    password: Option<String>,
) -> Result<(), String> {
    let scope = Scope::parse(&scope).ok_or("unknown consent scope")?;
    let request = state.consents.lock().ok().and_then(|queue| {
        queue
            .drafts()
            .iter()
            .find(|draft| draft.request().id == request_id)
            .map(|draft| draft.request().clone())
    });
    let command = {
        let mut queue = state.consents.lock().map_err(|_| "consent lock poisoned")?;
        queue.answer(&request_id, approved, scope, password.as_deref())
    }
    .ok_or("consent is not pending or still requires a password")?;

    if let Err(error) = state.send(command) {
        if let Some(request) = request {
            if let Ok(mut queue) = state.consents.lock() {
                queue.push(request);
            }
        }
        return Err(error);
    }
    publish_consents(&app, &state);
    Ok(())
}

#[tauri::command]
pub fn stop_agent(app: AppHandle) -> Result<(), String> {
    request_stop(&app)
}

#[tauri::command]
pub fn resume_agent(app: AppHandle) -> Result<(), String> {
    request_resume(&app)
}

#[tauri::command]
pub fn hide_palette(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("palette") {
        window.hide().map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn validated_external_url(value: &str) -> Result<&str, String> {
    let url = value.trim();
    let scheme = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    let scheme_ok = scheme.starts_with("http://") || scheme.starts_with("https://");
    let clean = !url.chars().any(|ch| ch.is_control() || ch.is_whitespace());
    let host = url
        .split_once("://")
        .map(|(_, rest)| rest.split('/').next().unwrap_or_default())
        .unwrap_or_default();
    let host_ok = !host.is_empty() && !host.starts_with('?') && !host.starts_with('#');
    if !scheme_ok || !clean || !host_ok {
        return Err("only http and https links can be opened".to_string());
    }
    Ok(url)
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    let url = validated_external_url(&url)?;
    Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("could not open the link: {error}"))
}

#[tauri::command]
pub fn ready(state: State<'_, AppState>) -> ReadyPayload {
    let status = state
        .status
        .lock()
        .map(|status| status.view())
        .unwrap_or_else(|_| StatusModel::default().view());
    let consents = state
        .consents
        .lock()
        .map(|queue| ConsentList {
            requests: queue.drafts().iter().map(web::consent_view).collect(),
        })
        .unwrap_or(ConsentList {
            requests: Vec::new(),
        });
    let settings = state
        .llm
        .lock()
        .map(|llm| llm.view())
        .unwrap_or_else(|_| LlmState::default().view());
    ReadyPayload {
        stopped: status.state == VisualState::Stopped,
        connected: status.state != VisualState::Offline,
        status,
        icons: state.icons.clone(),
        consents,
        settings,
    }
}

#[cfg(test)]
mod tests {
    use super::validated_external_url;

    #[test]
    fn external_url_allows_only_http_and_https_with_a_host() {
        assert_eq!(
            validated_external_url(" https://example.com/a?b=1 "),
            Ok("https://example.com/a?b=1")
        );
        assert_eq!(
            validated_external_url("http://localhost:3000"),
            Ok("http://localhost:3000")
        );
        assert_eq!(
            validated_external_url("HTTPS://example.com"),
            Ok("HTTPS://example.com")
        );
        assert!(validated_external_url("javascript:alert(1)").is_err());
        assert!(validated_external_url("file:///etc/passwd").is_err());
        assert!(validated_external_url("https://example.com/a b").is_err());
        assert!(validated_external_url("https://").is_err());
        assert!(validated_external_url("https://?q=1").is_err());
        assert!(validated_external_url("").is_err());
    }
}
