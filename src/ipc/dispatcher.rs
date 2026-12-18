use super::protocol::{HarnessMessage, UiMessage};
use super::writer::PipeWriter;
use crate::fs_permissions::{
    ConsentRequest, ConsentResponse, FsPermissionGate, PathOperation, PermissionDecision,
};
use crate::lifecycle::SessionLifecycle;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, mpsc, oneshot, Mutex};

/// Coordinates communication between the Windows Named Pipe and the harness engine.
#[derive(Clone)]
pub struct IpcDispatcher {
    writer: PipeWriter,
    gate: Arc<FsPermissionGate>,
    pending_consents: Arc<Mutex<HashMap<String, oneshot::Sender<ConsentResponse>>>>,
    is_terminated: Arc<AtomicBool>,
    lifecycle: SessionLifecycle,
}

impl IpcDispatcher {
    pub fn new(
        writer: PipeWriter,
        gate: Arc<FsPermissionGate>,
        pending_consents: Arc<Mutex<HashMap<String, oneshot::Sender<ConsentResponse>>>>,
    ) -> Self {
        Self::with_shared_state(
            writer,
            gate,
            pending_consents,
            Arc::new(AtomicBool::new(false)),
            SessionLifecycle::start_session(Vec::new()),
        )
    }

    /// Builds a dispatcher that shares the daemon's termination flag with every
    /// other client. A kill switch pressed in the Qt UI stops the MCP client's
    /// requests too; state has one owner.
    pub fn with_shared_state(
        writer: PipeWriter,
        gate: Arc<FsPermissionGate>,
        pending_consents: Arc<Mutex<HashMap<String, oneshot::Sender<ConsentResponse>>>>,
        is_terminated: Arc<AtomicBool>,
        lifecycle: SessionLifecycle,
    ) -> Self {
        Self {
            writer,
            gate,
            pending_consents,
            is_terminated,
            lifecycle,
        }
    }

    /// Spawns a background task that drains consent requests from `ChannelConsentBridge`
    /// and broadcasts them to every connected client.
    ///
    /// A consent prompt belongs to the operator, not to the connection that
    /// happened to start the operation. Any client may answer it; the pending
    /// map is keyed by request id, so the answer is routed back to the waiting
    /// `oneshot` regardless of which connection carried it.
    pub fn start_consent_forwarder(
        hub: broadcast::Sender<HarnessMessage>,
        mut rx: mpsc::Receiver<(ConsentRequest, oneshot::Sender<ConsentResponse>)>,
        pending_consents: Arc<Mutex<HashMap<String, oneshot::Sender<ConsentResponse>>>>,
    ) {
        tokio::spawn(async move {
            while let Some((req, resp_tx)) = rx.recv().await {
                let tier = if req.requires_password || req.is_high_risk {
                    2
                } else {
                    1
                };
                let msg = HarnessMessage::ConsentRequest {
                    id: req.id.clone(),
                    path: req.path.to_string_lossy().to_string(),
                    operation: format!("{}", req.operation),
                    reason: req.reason.clone(),
                    is_high_risk: req.is_high_risk,
                    requires_password: req.requires_password,
                    tier,
                };

                {
                    let mut lock = pending_consents.lock().await;
                    lock.insert(req.id.clone(), resp_tx);
                }

                if hub.send(msg).is_err() {
                    eprintln!(
                        "[Harness IPC] Consent request {} has no connected client to show it to",
                        req.id
                    );
                }
            }
        });
    }

    /// Dispatches a single incoming `UiMessage` received from the Qt UI.
    pub async fn dispatch_message(
        &self,
        msg: UiMessage,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        if self.is_terminated.load(Ordering::Acquire) {
            match msg {
                UiMessage::Resume { .. } => {
                    if self.lifecycle.resume_session() {
                        self.is_terminated.store(false, Ordering::Release);
                        self.writer
                            .send_message(&HarnessMessage::StateChange {
                                state: "Idle".to_string(),
                            })
                            .await?;
                    }
                    return Ok(());
                }
                UiMessage::GetSessionStatus { id } => {
                    let status = self.lifecycle.get_session_status();
                    self.writer
                        .send_message(&HarnessMessage::SessionStatus {
                            id,
                            running: status.running,
                            ui_attached: status.ui_attached,
                            scope: status.scope,
                        })
                        .await?;
                    return Ok(());
                }
                _ => return Ok(()),
            }
        }

        match msg {
            UiMessage::ClientHello { .. } => {}

            UiMessage::Ping { id } => {
                self.writer
                    .send_message(&HarnessMessage::Pong { id })
                    .await?;
            }

            UiMessage::ConsentResponse {
                request_id,
                approved,
                scope_expansion,
                password_provided,
                operator_notes,
                ..
            } => {
                let mut lock = self.pending_consents.lock().await;
                if let Some(sender) = lock.remove(&request_id) {
                    let resp = ConsentResponse {
                        request_id,
                        approved,
                        scope_expansion,
                        operator_notes,
                        password_provided,
                    };
                    let _ = sender.send(resp);
                } else {
                    eprintln!(
                        "[Harness IPC] Warning: Received response for unknown consent request: {}",
                        request_id
                    );
                }
            }

            UiMessage::PromptSubmit { text, .. } => {
                let dispatcher = self.clone();
                tokio::spawn(async move {
                    if let Err(e) = dispatcher.handle_prompt_submission(text).await {
                        eprintln!("[Harness IPC] Error handling prompt: {}", e);
                    }
                });
            }

            UiMessage::ActionChip { chip, .. } => match chip.as_str() {
                "Stop" => {
                    self.writer
                        .send_message(&HarnessMessage::StateChange {
                            state: "Idle".to_string(),
                        })
                        .await?;
                    self.writer
                        .send_message(&HarnessMessage::Transcript {
                            sender: "System".to_string(),
                            text: "Execution stopped by user.".to_string(),
                        })
                        .await?;
                }
                "Summarize" => {
                    let dispatcher = self.clone();
                    tokio::spawn(async move {
                        if let Err(e) = dispatcher
                            .handle_prompt_submission(
                                "Summarize recent system activities and audit log.".to_string(),
                            )
                            .await
                        {
                            eprintln!("[Harness IPC] Error handling summarize: {}", e);
                        }
                    });
                }
                "Code" => {
                    let dispatcher = self.clone();
                    tokio::spawn(async move {
                        if let Err(e) = dispatcher
                            .handle_prompt_submission(
                                "Analyze and inspect workspace codebase.".to_string(),
                            )
                            .await
                        {
                            eprintln!("[Harness IPC] Error handling code: {}", e);
                        }
                    });
                }
                "Search" => {
                    let dispatcher = self.clone();
                    tokio::spawn(async move {
                        if let Err(e) = dispatcher
                            .handle_prompt_submission(
                                "Search project files and inspect security policies.".to_string(),
                            )
                            .await
                        {
                            eprintln!("[Harness IPC] Error handling search: {}", e);
                        }
                    });
                }
                _ => {
                    let dispatcher = self.clone();
                    tokio::spawn(async move {
                        if let Err(e) = dispatcher.handle_prompt_submission(chip).await {
                            eprintln!("[Harness IPC] Error handling chip: {}", e);
                        }
                    });
                }
            },

            UiMessage::Kill { .. } => {
                self.is_terminated.store(true, Ordering::Release);
                self.writer
                    .send_message(&HarnessMessage::StateChange {
                        state: "Terminated".to_string(),
                    })
                    .await?;
                self.writer
                    .send_message(&HarnessMessage::SessionTerminated {
                        reason: "kill_switch".to_string(),
                    })
                    .await?;
                self.lifecycle.stop_session();
            }

            UiMessage::Resume { .. } => {
                if self.lifecycle.resume_session() {
                    self.is_terminated.store(false, Ordering::Release);
                }
                self.writer
                    .send_message(&HarnessMessage::StateChange {
                        state: if self.is_terminated.load(Ordering::Acquire) {
                            "Terminated".to_string()
                        } else {
                            "Idle".to_string()
                        },
                    })
                    .await?;
            }

            UiMessage::GetSessionStatus { id } => {
                let status = self.lifecycle.get_session_status();
                self.writer
                    .send_message(&HarnessMessage::SessionStatus {
                        id,
                        running: status.running,
                        ui_attached: status.ui_attached,
                        scope: status.scope,
                    })
                    .await?;
            }

            UiMessage::Request { id, .. } => {
                // Requests are intercepted by `serve_client`, which owns the
                // request/response envelope and the UI service. Reaching this
                // dispatcher is a wiring bug, not a client error.
                return Err(format!(
                    "request {id} reached the UI dispatcher; it must be handled by the request loop"
                )
                .into());
            }
        }

        Ok(())
    }

    /// Handles a user prompt submission with state transitions, permission checking,
    /// and streaming response chunks.
    async fn handle_prompt_submission(
        &self,
        text: String,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        if self.is_terminated.load(Ordering::Acquire)
            || !self.lifecycle.get_session_status().running
        {
            return Ok(());
        }

        // 1. Transition to Thinking
        self.writer
            .send_message(&HarnessMessage::StateChange {
                state: "Thinking".to_string(),
            })
            .await?;

        // Small simulation delay to mimic controller reasoning. A session stop
        // cancels the in-flight task without shutting down the daemon.
        let stopped = tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(350)) => false,
            _ = self.lifecycle.wait_until_stopped() => true,
        };
        if stopped {
            return Ok(());
        }

        let lower = text.to_lowercase();

        // Check if the prompt requests inspecting a sensitive path or normal path
        let (target_path, target_op, tool_name) = if lower.contains("audit")
            || lower.contains("log")
        {
            ("audit/audit.log", PathOperation::Read, "read_audit_log")
        } else if lower.contains("vault") || lower.contains("secret") || lower.contains("password")
        {
            ("/vault/keys.json", PathOperation::Read, "read_vault")
        } else if lower.contains("config") || lower.contains("permission") {
            (
                "config/permissions.json",
                PathOperation::Read,
                "read_config",
            )
        } else if lower.contains("write") || lower.contains("save") {
            ("output/result.txt", PathOperation::Write, "write_output")
        } else {
            ("README.md", PathOperation::Read, "list_directory")
        };

        // 2. Transition to Executing
        self.writer
            .send_message(&HarnessMessage::StateChange {
                state: "Executing".to_string(),
            })
            .await?;

        // 3. Emit tool started event
        self.writer
            .send_message(&HarnessMessage::ToolEvent {
                event_kind: "started".to_string(),
                tool_name: tool_name.to_string(),
                args: serde_json::json!({ "path": target_path, "operation": format!("{}", target_op) }),
                output: None,
                error: None,
                risk_level: if target_path.contains("vault") { "high".to_string() } else { "low".to_string() },
            })
            .await?;

        // 4. Check permission with the FsPermissionGate (will trigger Tier 1 or Tier 2 consent if needed!)
        let decision = tokio::select! {
            decision = self
                .gate
                .check_permission(Some("agent-ui"), Path::new(target_path), target_op) => decision,
            _ = self.lifecycle.wait_until_stopped() => return Ok(()),
        };

        let (allowed, detail) = match decision {
            PermissionDecision::Granted => {
                (true, "Permission granted by policy/vault.".to_string())
            }
            PermissionDecision::Denied { reason } => {
                (false, format!("Permission denied: {}", reason))
            }
            PermissionDecision::PendingConsent { request_id } => {
                (false, format!("Operation pending consent ({})", request_id))
            }
        };

        // 5. Emit tool completed/failed event
        self.writer
            .send_message(&HarnessMessage::ToolEvent {
                event_kind: if allowed {
                    "completed".to_string()
                } else {
                    "failed".to_string()
                },
                tool_name: tool_name.to_string(),
                args: serde_json::json!({ "path": target_path }),
                output: if allowed {
                    Some(format!("Accessed '{}' successfully.", target_path))
                } else {
                    None
                },
                error: if !allowed { Some(detail.clone()) } else { None },
                risk_level: if target_path.contains("vault") {
                    "high".to_string()
                } else {
                    "low".to_string()
                },
            })
            .await?;

        // 6. Stream response chunks back to the chat transcript
        let response_text = if allowed {
            format!(
                "I have processed your request: \"{}\".\n\nSecurity Gate: Access to `{}` was verified and permitted.\nDetails: {}\nStatus: Ready for next task.",
                text, target_path, detail
            )
        } else {
            format!(
                "Notice: Access to `{}` was blocked by the Automatron Security Gate.\n\nReason: {}\nThe operation was audited and securely denied.",
                target_path, detail
            )
        };

        // Stream in natural-sized token chunks
        for word in response_text.split_inclusive(' ') {
            if self.is_terminated.load(Ordering::Acquire)
                || !self.lifecycle.get_session_status().running
            {
                return Ok(());
            }
            self.writer
                .send_message(&HarnessMessage::ResponseChunk {
                    chunk: word.to_string(),
                })
                .await?;
            tokio::time::sleep(Duration::from_millis(40)).await;
        }

        if self.is_terminated.load(Ordering::Acquire)
            || !self.lifecycle.get_session_status().running
        {
            return Ok(());
        }

        // 7. Complete response and transition back to Idle
        self.writer
            .send_message(&HarnessMessage::ResponseComplete)
            .await?;
        self.writer
            .send_message(&HarnessMessage::StateChange {
                state: "Idle".to_string(),
            })
            .await?;

        Ok(())
    }
}
