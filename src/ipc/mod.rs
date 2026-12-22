pub mod dispatcher;
pub mod protocol;
pub mod ui;
pub mod writer;

pub use dispatcher::IpcDispatcher;
pub use protocol::{HarnessMessage, UiMessage};
pub use ui::{UiRequest, UiResponse, UiService, WireError};
pub use writer::PipeWriter;

use crate::fs_permissions::{ConsentRequest, ConsentResponse, FsPermissionGate};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tokio::io::AsyncBufReadExt;
use tokio::sync::{broadcast, mpsc, oneshot, Mutex};

#[cfg(windows)]
use tokio::net::windows::named_pipe::ServerOptions;

#[cfg(unix)]
use tokio::net::UnixListener;

const BROADCAST_CAPACITY: usize = 256;

struct IpcState {
    gate: Arc<FsPermissionGate>,
    pending_consents: Arc<Mutex<HashMap<String, oneshot::Sender<ConsentResponse>>>>,
    is_terminated: Arc<AtomicBool>,
    hub: broadcast::Sender<HarnessMessage>,
    service: Arc<UiService>,
}

pub async fn run_ipc_server(
    pipe_name: &str,
    gate: Arc<FsPermissionGate>,
    consent_rx: mpsc::Receiver<(ConsentRequest, oneshot::Sender<ConsentResponse>)>,
    service: Arc<UiService>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (hub, _) = broadcast::channel(BROADCAST_CAPACITY);
    let pending_consents = Arc::new(Mutex::new(HashMap::new()));

    IpcDispatcher::start_consent_forwarder(hub.clone(), consent_rx, Arc::clone(&pending_consents));

    let state = Arc::new(IpcState {
        gate,
        pending_consents,
        is_terminated: Arc::new(AtomicBool::new(false)),
        hub,
        service,
    });

    #[cfg(windows)]
    {
        run_ipc_server_windows(pipe_name, state).await
    }

    #[cfg(unix)]
    {
        run_ipc_server_unix(pipe_name, state).await
    }
}

#[cfg(windows)]
async fn run_ipc_server_windows(
    pipe_name: &str,
    state: Arc<IpcState>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    eprintln!(
        "[Harness IPC] Creating Windows Named Pipe at '{}'...",
        pipe_name
    );

    let mut server = ServerOptions::new()
        .first_pipe_instance(true)
        .max_instances(255)
        .create(pipe_name)?;

    loop {
        match server.connect().await {
            Ok(()) => {
                let (reader, writer) = tokio::io::split(server);
                let pipe_writer = PipeWriter::new(writer);
                let state = Arc::clone(&state);
                tokio::spawn(async move {
                    if let Err(err) = serve_client(pipe_writer, reader, state).await {
                        eprintln!("[Harness IPC] Client ended with an error: {err}");
                    }
                });

                server = ServerOptions::new().max_instances(255).create(pipe_name)?;
            }
            Err(err) => eprintln!("[Harness IPC] Accept failed: {err}"),
        }
    }
}

#[cfg(unix)]
async fn run_ipc_server_unix(
    socket_path: &str,
    state: Arc<IpcState>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = std::fs::remove_file(socket_path);

    eprintln!(
        "[Harness IPC] Creating Unix domain socket at '{}'...",
        socket_path
    );
    let listener = UnixListener::bind(socket_path)?;
    eprintln!("[Harness IPC] Listening. The daemon stays up when clients disconnect.");

    let mut shutdown = Box::pin(tokio::signal::ctrl_c());

    loop {
        tokio::select! {
            _ = &mut shutdown => {
                eprintln!("[Harness IPC] Shutdown signal received.");
                break;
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

async fn serve_client<R>(
    pipe_writer: PipeWriter,
    reader: R,
    state: Arc<IpcState>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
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
    );

    pipe_writer
        .send_message(&HarnessMessage::StateChange {
            state: "Idle".to_string(),
        })
        .await?;

    let mut buf_reader = tokio::io::BufReader::new(reader);
    let mut line = String::new();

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
            Ok(UiMessage::Request { id, request }) => {
                let writer = pipe_writer.clone();
                let service = Arc::clone(&state.service);
                tokio::spawn(async move {
                    let response = tokio::task::spawn_blocking(move || service.handle(request))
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
