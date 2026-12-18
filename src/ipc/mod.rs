pub mod dispatcher;
pub mod protocol;
pub mod ui;
pub mod writer;

pub use dispatcher::IpcDispatcher;
pub use protocol::{HarnessMessage, UiMessage};
pub use ui::{UiRequest, UiResponse, UiService, WireError};
pub use writer::PipeWriter;

use crate::fs_permissions::{ConsentRequest, ConsentResponse, FsPermissionGate};
use crate::lifecycle::{SessionLifecycle, UiAttachment};
use protocol::ClientRole;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tokio::io::AsyncBufReadExt;
use tokio::sync::{broadcast, mpsc, oneshot, Mutex};

#[cfg(windows)]
use tokio::net::windows::named_pipe::ServerOptions;

#[cfg(unix)]
use tokio::net::UnixListener;

/// How many broadcast messages are buffered per client before a slow client is
/// told it lagged. UI events are small; a client that falls this far behind is
/// not reading, and dropping old events is better than stalling the daemon.
const BROADCAST_CAPACITY: usize = 256;

/// Shared daemon state. One of each: gate, pending consents, termination flag,
/// broadcast hub, and UI service (with its one cache and revision counter).
struct IpcState {
    gate: Arc<FsPermissionGate>,
    pending_consents: Arc<Mutex<HashMap<String, oneshot::Sender<ConsentResponse>>>>,
    is_terminated: Arc<AtomicBool>,
    lifecycle: SessionLifecycle,
    hub: broadcast::Sender<HarnessMessage>,
    service: Arc<UiService>,
}

/// Runs the IPC server for Automatron.
///
/// On **Windows**: creates a Named Pipe at `pipe_name`
/// (e.g. `\\.\pipe\automatron-harness`).
/// On **Linux**: creates a Unix domain socket at `pipe_name`
/// (e.g. `/tmp/automatron-harness.sock`).
///
/// The server serves **multiple concurrent clients** (the Qt UI and the MCP
/// server) and **outlives them**: a client disconnect ends only that client's
/// task. The lifecycle owner stops the listener on an operator kill request or
/// Ctrl-C.
pub async fn run_ipc_server(
    pipe_name: &str,
    gate: Arc<FsPermissionGate>,
    consent_rx: mpsc::Receiver<(ConsentRequest, oneshot::Sender<ConsentResponse>)>,
    service: Arc<UiService>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    run_ipc_server_with_lifecycle(
        pipe_name,
        gate,
        consent_rx,
        service,
        SessionLifecycle::start_session(Vec::new()),
    )
    .await
}

/// Runs the IPC listener under the shared session-lifecycle owner.
pub async fn run_ipc_server_with_lifecycle(
    pipe_name: &str,
    gate: Arc<FsPermissionGate>,
    consent_rx: mpsc::Receiver<(ConsentRequest, oneshot::Sender<ConsentResponse>)>,
    service: Arc<UiService>,
    lifecycle: SessionLifecycle,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (hub, _) = broadcast::channel(BROADCAST_CAPACITY);
    let pending_consents = Arc::new(Mutex::new(HashMap::new()));

    // One forwarder for the whole daemon: a consent request must reach the Qt
    // UI (whichever connection that is) and any client may answer it.
    IpcDispatcher::start_consent_forwarder(hub.clone(), consent_rx, Arc::clone(&pending_consents));

    let state = Arc::new(IpcState {
        gate,
        pending_consents,
        is_terminated: Arc::new(AtomicBool::new(false)),
        lifecycle: lifecycle.clone(),
        hub,
        service,
    });

    #[cfg(windows)]
    {
        run_ipc_server_windows(pipe_name, state, lifecycle).await
    }

    #[cfg(unix)]
    {
        run_ipc_server_unix(pipe_name, state, lifecycle).await
    }
}

// ---------------------------------------------------------------------------
// Windows Named Pipe transport
// ---------------------------------------------------------------------------
#[cfg(windows)]
async fn run_ipc_server_windows(
    pipe_name: &str,
    state: Arc<IpcState>,
    lifecycle: SessionLifecycle,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    eprintln!(
        "[Harness IPC] Creating Windows Named Pipe at '{}'...",
        pipe_name
    );

    let mut server = ServerOptions::new()
        .first_pipe_instance(true)
        .max_instances(255)
        .create(pipe_name)?;

    let mut shutdown = lifecycle.subscribe_shutdown();
    let mut ctrl_c = Box::pin(tokio::signal::ctrl_c());
    loop {
        tokio::select! {
            _ = &mut ctrl_c => {
                lifecycle.shutdown_daemon("ctrl_c");
                break;
            }
            changed = shutdown.changed() => {
                if changed.is_err() || shutdown.borrow().is_some() {
                    break;
                }
            }
            connected = server.connect() => match connected {
            Ok(()) => {
                let (reader, writer) = tokio::io::split(server);
                let pipe_writer = PipeWriter::new(writer);
                let state = Arc::clone(&state);
                tokio::spawn(async move {
                    if let Err(err) = serve_client(pipe_writer, reader, state).await {
                        eprintln!("[Harness IPC] Client ended with an error: {err}");
                    }
                });

                // A new instance is required for each connection; the first
                // one was created with `first_pipe_instance(true)`.
                server = ServerOptions::new().max_instances(255).create(pipe_name)?;
            }
            Err(err) => eprintln!("[Harness IPC] Accept failed: {err}"),
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Linux / Unix domain socket transport
// ---------------------------------------------------------------------------
#[cfg(unix)]
async fn run_ipc_server_unix(
    socket_path: &str,
    state: Arc<IpcState>,
    lifecycle: SessionLifecycle,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // A stale socket from a crashed daemon is unlinked only after a bind
    // failure is not possible; the standard pattern is to try to bind, and on
    // `AddrInUse` prove it is dead before removing it. Keeping the simple
    // remove here matches the previous daemon and is safe because this process
    // is the single owner of the path while running.
    let _ = std::fs::remove_file(socket_path);

    eprintln!(
        "[Harness IPC] Creating Unix domain socket at '{}'...",
        socket_path
    );
    let listener = UnixListener::bind(socket_path)?;
    eprintln!("[Harness IPC] Listening. The daemon stays up when clients disconnect.");

    let mut shutdown = lifecycle.subscribe_shutdown();
    let mut ctrl_c = Box::pin(tokio::signal::ctrl_c());

    loop {
        tokio::select! {
            _ = &mut ctrl_c => {
                eprintln!("[Harness IPC] Shutdown signal received.");
                lifecycle.shutdown_daemon("ctrl_c");
                break;
            }
            changed = shutdown.changed() => {
                if changed.is_err() || shutdown.borrow().is_some() {
                    eprintln!("[Harness IPC] Session stop requested.");
                    break;
                }
            }
            accepted = listener.accept() => {
                match accepted {
                    Ok((stream, _addr)) => {
                        let (reader, writer) = tokio::io::split(stream);
                        let pipe_writer = PipeWriter::new(writer);
                        let state = Arc::clone(&state);
                        tokio::spawn(async move {
                            if let Err(err) = serve_client(pipe_writer, reader, state).await {
                                eprintln!("[Harness IPC] Client ended with an error: {err}");
                            }
                        });
                    }
                    Err(err) => eprintln!("[Harness IPC] Accept failed: {err}"),
                }
            }
        }
    }

    let _ = std::fs::remove_file(socket_path);
    Ok(())
}

// ---------------------------------------------------------------------------
// Shared protocol handler (transport-independent)
// ---------------------------------------------------------------------------
async fn serve_client<R>(
    pipe_writer: PipeWriter,
    reader: R,
    state: Arc<IpcState>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    // Every client sees the daemon's broadcast stream (consent prompts, state
    // changes, tool events). A per-client task serializes writes through the
    // shared `PipeWriter` mutex, so request responses and broadcasts cannot
    // interleave mid-line.
    let mut hub_rx = state.hub.subscribe();
    let broadcast_writer = pipe_writer.clone();
    let forwarder = tokio::spawn(async move {
        loop {
            match hub_rx.recv().await {
                Ok(message) => {
                    if broadcast_writer.send_message(&message).await.is_err() {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    eprintln!("[Harness IPC] Client lagged; dropped {skipped} broadcast messages");
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    let dispatcher = IpcDispatcher::with_shared_state(
        pipe_writer.clone(),
        Arc::clone(&state.gate),
        Arc::clone(&state.pending_consents),
        Arc::clone(&state.is_terminated),
        state.lifecycle.clone(),
    );

    // Initial ready state, sent only to this client.
    pipe_writer
        .send_message(&HarnessMessage::StateChange {
            state: "Idle".to_string(),
        })
        .await?;

    let mut buf_reader = tokio::io::BufReader::new(reader);
    let mut line = String::new();
    let mut ui_attachment: Option<UiAttachment> = None;

    loop {
        line.clear();
        let read = buf_reader.read_line(&mut line).await?;
        if read == 0 {
            break;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        match serde_json::from_str::<UiMessage>(trimmed) {
            Ok(UiMessage::ClientHello {
                role: ClientRole::DesktopUi,
            }) => {
                if ui_attachment.is_none() {
                    ui_attachment = Some(state.lifecycle.attach_ui());
                }
            }
            Ok(UiMessage::ClientHello {
                role: ClientRole::Other,
            }) => {}
            Ok(UiMessage::Request { id, request }) => {
                // Tool calls run off the read loop: one slow backend call (or
                // one waiting on operator consent) must not block pings,
                // consent answers, or a second client on this connection.
                let writer = pipe_writer.clone();
                let service = Arc::clone(&state.service);
                let lifecycle = state.lifecycle.clone();
                tokio::spawn(async move {
                    let response = tokio::task::spawn_blocking(move || {
                        service.handle_with_lifecycle(request, &lifecycle)
                    })
                    .await
                    .unwrap_or_else(|join_err| {
                        Err(WireError::internal(format!(
                            "UI request task failed: {join_err}"
                        )))
                    });

                    let message = match response {
                        Ok(result) => HarnessMessage::Response { id, result },
                        Err(error) => HarnessMessage::ResponseError { id, error },
                    };
                    let _ = writer.send_message(&message).await;
                });
            }
            Ok(ui_msg) => {
                if let Err(err) = dispatcher.dispatch_message(ui_msg).await {
                    eprintln!("[Harness IPC] Error handling message: {err}");
                    let _ = pipe_writer
                        .send_message(&HarnessMessage::Error {
                            message: format!("Dispatch error: {err}"),
                        })
                        .await;
                }
            }
            Err(err) => {
                eprintln!("[Harness IPC] Failed to parse UI message: {err} | Raw: {trimmed}");
            }
        }
    }

    forwarder.abort();
    eprintln!("[Harness IPC] Client disconnected.");
    Ok(())
}
