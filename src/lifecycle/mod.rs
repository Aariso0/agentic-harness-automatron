//! Owns the daemon session lifetime and its operator-visible status.
//!
//! The Qt application owns the visual indicator and native hotkey. This module
//! owns the daemon-side session state so all IPC clients observe one lifecycle
//! and a kill request shuts the daemon down cleanly.

use serde::Serialize;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use tokio::sync::watch;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionStatus {
    pub running: bool,
    pub ui_attached: bool,
    pub scope: Vec<String>,
}

struct SessionState {
    state: AtomicU8,
    transition: StdMutex<()>,
    ui_clients: AtomicUsize,
    scope: Vec<String>,
    session_active: watch::Sender<bool>,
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
        let (session_active, _) = watch::channel(true);
        let (shutdown, _) = watch::channel(None);
        Self {
            state: Arc::new(SessionState {
                state: AtomicU8::new(SESSION_ACTIVE),
                transition: StdMutex::new(()),
                ui_clients: AtomicUsize::new(0),
                scope,
                session_active,
                shutdown,
            }),
        }
    }

    /// Returns a point-in-time view suitable for the status UI/API.
    pub fn get_session_status(&self) -> SessionStatus {
        SessionStatus {
            running: self.state.state.load(Ordering::Acquire) == SESSION_ACTIVE,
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

    /// Stops the current session without stopping the daemon process.
    /// Returns true only when this call changed an active session to stopped.
    pub fn stop_session(&self) -> bool {
        let _guard = self
            .state
            .transition
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if self.state.state.load(Ordering::Acquire) != SESSION_ACTIVE {
            return false;
        }
        self.state.state.store(SESSION_STOPPED, Ordering::Release);
        self.state.session_active.send_replace(false);
        true
    }

    /// Resumes a stopped session while the daemon is still alive.
    pub fn resume_session(&self) -> bool {
        let _guard = self
            .state
            .transition
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if self.state.state.load(Ordering::Acquire) != SESSION_STOPPED {
            return false;
        }
        self.state.state.store(SESSION_ACTIVE, Ordering::Release);
        self.state.session_active.send_replace(true);
        true
    }

    /// Requests a clean daemon process shutdown. Returns true only once.
    pub fn shutdown_daemon(&self, reason: impl Into<String>) -> bool {
        let _guard = self
            .state
            .transition
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if self.state.state.load(Ordering::Acquire) == SESSION_SHUTTING_DOWN {
            return false;
        }
        self.state
            .state
            .store(SESSION_SHUTTING_DOWN, Ordering::Release);
        self.state.session_active.send_replace(false);
        self.state.shutdown.send_replace(Some(reason.into()));
        true
    }

    /// Waits until the session is stopped or daemon shutdown begins.
    pub async fn wait_until_stopped(&self) {
        let mut active = self.state.session_active.subscribe();
        loop {
            if !*active.borrow() {
                return;
            }
            if active.changed().await.is_err() {
                return;
            }
        }
    }

    /// Subscribes to the process shutdown signal.
    pub fn subscribe_shutdown(&self) -> watch::Receiver<Option<String>> {
        self.state.shutdown.subscribe()
    }
}

const SESSION_ACTIVE: u8 = 0;
const SESSION_STOPPED: u8 = 1;
const SESSION_SHUTTING_DOWN: u8 = 2;

/// RAII marker for a connected desktop UI client.
pub struct UiAttachment {
    state: Arc<SessionState>,
}

impl Drop for UiAttachment {
    fn drop(&mut self) {
        self.state.ui_clients.fetch_sub(1, Ordering::AcqRel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_and_resume_change_session_without_requesting_daemon_shutdown() {
        let lifecycle = SessionLifecycle::start_session(vec!["/workspace".to_string()]);
        let shutdown = lifecycle.subscribe_shutdown();

        assert!(lifecycle.get_session_status().running);
        assert_eq!(lifecycle.get_session_status().scope, ["/workspace"]);
        assert!(lifecycle.stop_session());
        assert!(!lifecycle.get_session_status().running);
        assert!(!shutdown.has_changed().expect("shutdown channel open"));

        assert!(lifecycle.resume_session());
        assert!(lifecycle.get_session_status().running);
        assert!(lifecycle.stop_session());
        assert!(!lifecycle.stop_session());
    }

    #[test]
    fn daemon_shutdown_is_separate_and_prevents_resume() {
        let lifecycle = SessionLifecycle::start_session(Vec::new());
        let mut shutdown = lifecycle.subscribe_shutdown();

        assert!(lifecycle.stop_session());
        assert!(lifecycle.shutdown_daemon("test_shutdown"));
        assert!(!lifecycle.shutdown_daemon("duplicate"));
        assert!(!lifecycle.resume_session());
        assert!(!lifecycle.get_session_status().running);
        assert!(shutdown.has_changed().expect("shutdown channel open"));
        assert_eq!(
            shutdown.borrow_and_update().as_deref(),
            Some("test_shutdown")
        );
    }

    #[test]
    fn ui_attachment_tracks_live_desktop_clients() {
        let lifecycle = SessionLifecycle::start_session(Vec::new());
        let first = lifecycle.attach_ui();
        let second = lifecycle.attach_ui();
        assert!(lifecycle.get_session_status().ui_attached);

        drop(first);
        assert!(lifecycle.get_session_status().ui_attached);
        drop(second);
        assert!(!lifecycle.get_session_status().ui_attached);
    }
}
