use super::protocol::HarnessMessage;
use std::sync::Arc;
use tokio::io::{AsyncWriteExt, WriteHalf};
use tokio::net::windows::named_pipe::NamedPipeServer;
use tokio::sync::Mutex;

/// Thread-safe writer for sending newline-delimited JSON messages over a Windows Named Pipe.
#[derive(Clone)]
pub struct PipeWriter {
    writer: Arc<Mutex<WriteHalf<NamedPipeServer>>>,
}

impl PipeWriter {
    pub fn new(writer: WriteHalf<NamedPipeServer>) -> Self {
        Self {
            writer: Arc::new(Mutex::new(writer)),
        }
    }

    /// Serialize a `HarnessMessage` to JSON, append a newline, and flush to the pipe.
    pub async fn send_message(&self, msg: &HarnessMessage) -> Result<(), std::io::Error> {
        let mut json = serde_json::to_string(msg)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        json.push('\n');

        let mut lock = self.writer.lock().await;
        lock.write_all(json.as_bytes()).await?;
        lock.flush().await?;
        Ok(())
    }
}
