use super::protocol::HarnessMessage;
use std::sync::Arc;
use tokio::io::{AsyncWrite, AsyncWriteExt, WriteHalf};
use tokio::sync::Mutex;

// ---------------------------------------------------------------------------
// Platform-specific write half types
// ---------------------------------------------------------------------------
#[cfg(windows)]
use tokio::net::windows::named_pipe::NamedPipeServer;

#[cfg(unix)]
use tokio::net::UnixStream;

// ---------------------------------------------------------------------------
// WriteHalfKind — enum-based writer abstraction
// ---------------------------------------------------------------------------
/// Enum wrapper for platform-specific write halves.
/// Allows the same `PipeWriter` API on both Windows (Named Pipe) and Linux (Unix socket).
pub enum WriteHalfKind {
    #[cfg(windows)]
    NamedPipe(WriteHalf<NamedPipeServer>),
    #[cfg(unix)]
    Unix(WriteHalf<UnixStream>),
}

impl AsyncWrite for WriteHalfKind {
    fn poll_write(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &[u8],
    ) -> std::task::Poll<std::io::Result<usize>> {
        match self.get_mut() {
            #[cfg(windows)]
            WriteHalfKind::NamedPipe(ref mut inner) => {
                std::pin::Pin::new(inner).poll_write(cx, buf)
            }
            #[cfg(unix)]
            WriteHalfKind::Unix(ref mut inner) => {
                std::pin::Pin::new(inner).poll_write(cx, buf)
            }
        }
    }

    fn poll_flush(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        match self.get_mut() {
            #[cfg(windows)]
            WriteHalfKind::NamedPipe(ref mut inner) => {
                std::pin::Pin::new(inner).poll_flush(cx)
            }
            #[cfg(unix)]
            WriteHalfKind::Unix(ref mut inner) => {
                std::pin::Pin::new(inner).poll_flush(cx)
            }
        }
    }

    fn poll_shutdown(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        match self.get_mut() {
            #[cfg(windows)]
            WriteHalfKind::NamedPipe(ref mut inner) => {
                std::pin::Pin::new(inner).poll_shutdown(cx)
            }
            #[cfg(unix)]
            WriteHalfKind::Unix(ref mut inner) => {
                std::pin::Pin::new(inner).poll_shutdown(cx)
            }
        }
    }
}

// ---------------------------------------------------------------------------
// PipeWriter — platform-agnostic, newline-delimited JSON sender
// ---------------------------------------------------------------------------
/// Thread-safe writer for sending newline-delimited JSON messages over
/// the IPC transport (Windows Named Pipe on Windows, Unix domain socket on Linux).
#[derive(Clone)]
pub struct PipeWriter {
    inner: Arc<Mutex<WriteHalfKind>>,
}

impl PipeWriter {
    #[cfg(windows)]
    pub fn new(writer: WriteHalf<NamedPipeServer>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(WriteHalfKind::NamedPipe(writer))),
        }
    }

    #[cfg(unix)]
    pub fn new(writer: WriteHalf<UnixStream>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(WriteHalfKind::Unix(writer))),
        }
    }

    /// Serialize a `HarnessMessage` to JSON, append a newline, and flush.
    pub async fn send_message(&self, msg: &HarnessMessage) -> Result<(), std::io::Error> {
        let mut json = serde_json::to_string(msg)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        json.push('\n');

        let mut lock = self.inner.lock().await;
        lock.write_all(json.as_bytes()).await?;
        lock.flush().await?;
        Ok(())
    }
}
