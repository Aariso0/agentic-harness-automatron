pub mod dispatcher;
pub mod protocol;
pub mod writer;

pub use dispatcher::IpcDispatcher;
pub use protocol::{HarnessMessage, UiMessage};
pub use writer::PipeWriter;

use crate::fs_permissions::{ConsentRequest, ConsentResponse, FsPermissionGate};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::AsyncBufReadExt;
use tokio::sync::{mpsc, oneshot, Mutex};

#[cfg(windows)]
use tokio::net::windows::named_pipe::ServerOptions;

#[cfg(unix)]
use tokio::net::UnixListener;

/// Runs the IPC server for Automatron.
///
/// On **Windows**: Creates a Named Pipe at `pipe_name` (e.g. `\\.\pipe\automatron-harness`).
/// On **Linux**: Creates a Unix domain socket at `pipe_name` (e.g. `/tmp/automatron-harness.sock`).
///
/// Listens for a single Qt UI client connection, handles consent forwarding,
/// and dispatches incoming commands.
pub async fn run_ipc_server(
    pipe_name: &str,
    gate: Arc<FsPermissionGate>,
    consent_rx: mpsc::Receiver<(ConsentRequest, oneshot::Sender<ConsentResponse>)>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    #[cfg(windows)]
    {
        run_ipc_server_windows(pipe_name, gate, consent_rx).await
    }

    #[cfg(unix)]
    {
        run_ipc_server_unix(pipe_name, gate, consent_rx).await
    }
}

// ---------------------------------------------------------------------------
// Windows Named Pipe transport
// ---------------------------------------------------------------------------
#[cfg(windows)]
async fn run_ipc_server_windows(
    pipe_name: &str,
    gate: Arc<FsPermissionGate>,
    consent_rx: mpsc::Receiver<(ConsentRequest, oneshot::Sender<ConsentResponse>)>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    println!("[Harness IPC] Creating Windows Named Pipe at '{}'...", pipe_name);

    let server = ServerOptions::new()
        .first_pipe_instance(true)
        .max_instances(1)
        .create(pipe_name)?;

    println!("[Harness IPC] Waiting for Qt UI client to connect...");
    server.connect().await?;
    println!("[Harness IPC] Qt UI client connected successfully!");

    let (reader, writer) = tokio::io::split(server);
    let pipe_writer = PipeWriter::new(writer);

    serve_client(pipe_writer, reader, gate, consent_rx).await
}

// ---------------------------------------------------------------------------
// Linux / Unix domain socket transport
// ---------------------------------------------------------------------------
#[cfg(unix)]
async fn run_ipc_server_unix(
    socket_path: &str,
    gate: Arc<FsPermissionGate>,
    consent_rx: mpsc::Receiver<(ConsentRequest, oneshot::Sender<ConsentResponse>)>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Remove stale socket file if it exists
    let _ = std::fs::remove_file(socket_path);

    println!("[Harness IPC] Creating Unix domain socket at '{}'...", socket_path);

    let listener = UnixListener::bind(socket_path)?;

    println!("[Harness IPC] Waiting for Qt UI client to connect...");
    let (stream, _addr) = listener.accept().await?;
    println!("[Harness IPC] Qt UI client connected successfully!");

    let (reader, writer) = tokio::io::split(stream);
    let pipe_writer = PipeWriter::new(writer);

    serve_client(pipe_writer, reader, gate, consent_rx).await
}

// ---------------------------------------------------------------------------
// Shared protocol handler (transport-independent)
// ---------------------------------------------------------------------------
async fn serve_client<R>(
    pipe_writer: PipeWriter,
    reader: R,
    gate: Arc<FsPermissionGate>,
    consent_rx: mpsc::Receiver<(ConsentRequest, oneshot::Sender<ConsentResponse>)>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>>
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    let pending_consents = Arc::new(Mutex::new(HashMap::new()));

    // Start background task forwarding consent requests from FsPermissionGate to the UI
    IpcDispatcher::start_consent_forwarder(
        pipe_writer.clone(),
        consent_rx,
        Arc::clone(&pending_consents),
    );

    let dispatcher = IpcDispatcher::new(pipe_writer.clone(), gate, pending_consents);

    // Initial ready state broadcast
    pipe_writer
        .send_message(&HarnessMessage::StateChange {
            state: "Idle".to_string(),
        })
        .await?;

    let mut buf_reader = tokio::io::BufReader::new(reader);
    let mut line = String::new();

    while buf_reader.read_line(&mut line).await? > 0 {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            match serde_json::from_str::<UiMessage>(trimmed) {
                Ok(ui_msg) => {
                    if let Err(e) = dispatcher.dispatch_message(ui_msg).await {
                        eprintln!("[Harness IPC] Error handling message: {}", e);
                        let _ = pipe_writer
                            .send_message(&HarnessMessage::Error {
                                message: format!("Dispatch error: {}", e),
                            })
                            .await;
                    }
                }
                Err(err) => {
                    eprintln!("[Harness IPC] Failed to parse UI message: {} | Raw: {}", err, trimmed);
                }
            }
        }
        line.clear();
    }

    println!("[Harness IPC] Client disconnected. IPC channel closed.");
    Ok(())
}
