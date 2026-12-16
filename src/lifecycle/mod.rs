//! Owns the daemon session lifetime and its operator-visible status.
//!
//! The Qt application owns the visual indicator and native hotkey. This module
//! owns the daemon-side session state so all IPC clients observe one lifecycle
//! and a kill request shuts the daemon down cleanly.

use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::sync::watch;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionStatus {
    pub running: bool,
    pub ui_attached: bool,
    pub scope: Vec<String>,
}

struct SessionState {
    running: AtomicBool,
    ui_clients: AtomicUsize,
    scope: Vec<String>,
    shutdown: watch::Sender<Option<String>>,
}

/// Shared owner for the running daemon session.
#[derive(Clone)]
pub struct SessionLifecycle {
    state: Arc<SessionState>,
}

impl SessionLifecycle {
    /// Starts a new daemon session with the effective configured path scope.
    pub fn start_session(scope: Vec<String>) -> Self {
        let (shutdown, _) = watch::channel(None);
        Self {
            state: Arc::new(SessionState {
                running: AtomicBool::new(true),
                ui_clients: AtomicUsize::new(0),
                scope,
                shutdown,
            }),
        }
    }

    /// Returns a point-in-time view suitable for the status UI/API.
    pub fn get_session_status(&self) -> SessionStatus {
        SessionStatus {
            running: self.state.running.load(Ordering::Acquire),
            ui_attached: self.state.ui_clients.load(Ordering::Acquire) > 0,
            scope: self.state.scope.clone(),
        }
    }

    /// Marks a UI client as attached until the returned guard is dropped.
    pub fn attach_ui(&self) -> UiAttachment {
        self.state.ui_clients.fetch_add(1, Ordering::AcqRel);
        UiAttachment {
            state: Arc::clone(&self.state),
        }
    }

    /// Requests a clean process shutdown. Returns true only for the first stop.
    pub fn stop_session(&self, reason: impl Into<String>) -> bool {
        if self.state.running.swap(false, Ordering::AcqRel) {
            self.state.shutdown.send_replace(Some(reason.into()));
            true
        } else {
            false
        }
    }

    /// Subscribes to the process shutdown signal.
    pub fn subscribe_shutdown(&self) -> watch::Receiver<Option<String>> {
        self.state.shutdown.subscribe()
    }
}

/// RAII marker for a connected desktop UI client.
pub struct UiAttachment {
    state: Arc<SessionState>,
}

impl Drop for UiAttachment {
    fn drop(&mut self) {
        self.state.ui_clients.fetch_sub(1, Ordering::AcqRel);
    }
}
