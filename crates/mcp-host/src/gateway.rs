//! The gateway: one `rmcp` server that presents every mounted server's tools.
//!
//! The agent connects once to `$XDG_RUNTIME_DIR/automatron/mcp.sock` and sees
//! the aggregated catalog. `tools/list` is assembled from the registry, so a
//! crashed server disappears from the next list; `tools/call` is routed by the
//! `server.tool` prefix through the policy hook.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, Implementation, ListToolsResult, ServerCapabilities,
    ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use tokio::net::UnixListener;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use crate::McpHost;

/// The `ServerHandler` half of the gateway. One instance per connection is
/// cheap; the registry lives in the shared [`McpHost`].
#[derive(Clone)]
pub struct Gateway {
    host: Arc<McpHost>,
}

impl Gateway {
    /// Wraps a host as a servable `rmcp` server.
    pub fn new(host: Arc<McpHost>) -> Self {
        Self { host }
    }
}

impl ServerHandler for Gateway {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(
                "automatron-mcp-host",
                env!("CARGO_PKG_VERSION"),
            ))
            .with_instructions(
                "Every tool is named `server.tool`. Read `tools/list` again after a server \
                 crash: a tool that is gone stays gone until its server is remounted.",
            )
    }

    async fn list_tools(
        &self,
        _request: Option<rmcp::model::PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(self.host.catalog().await))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let result = self.host.call(request, Some(context.ct.clone())).await;
        Ok(CallToolResponse::Complete(result))
    }
}

/// A bound gateway socket. Dropping it stops the accept loop and unlinks the
/// socket file.
pub struct GatewayServer {
    path: PathBuf,
    shutdown: CancellationToken,
    task: JoinHandle<()>,
}

impl GatewayServer {
    /// The socket clients connect to.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Stops accepting, drops every connection task, and removes the socket.
    pub async fn shutdown(self) {
        self.shutdown.cancel();
        self.task.abort();
        let _ = tokio::fs::remove_file(&self.path).await;
    }
}

impl Drop for GatewayServer {
    fn drop(&mut self) {
        self.shutdown.cancel();
        let path = self.path.clone();
        let _ = std::fs::remove_file(path);
    }
}

/// Binds `$XDG_RUNTIME_DIR/automatron/mcp.sock` (or an explicit path) and serves
/// the aggregated catalog over newline-delimited JSON-RPC.
///
/// The socket is mode `0600` and its directory `0700`: filesystem permissions
/// are the only authentication. An existing socket that still answers means
/// another harness owns it; a socket that does not answer is assumed stale and
/// removed.
pub fn serve_gateway(
    host: Arc<McpHost>,
    socket_path: impl AsRef<Path>,
) -> std::io::Result<GatewayServer> {
    let path = socket_path.as_ref().to_path_buf();

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
            set_mode(parent, 0o700)?;
        }
    }

    match std::os::unix::net::UnixStream::connect(&path) {
        Ok(_) => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AddrInUse,
                format!(
                    "another harness is already serving the MCP gateway at {}",
                    path.display()
                ),
            ))
        }
        Err(_) => {
            // No listener: a crash left the path behind. Bind replaces it.
            let _ = std::fs::remove_file(&path);
        }
    }

    let listener = UnixListener::bind(&path)?;
    set_mode(&path, 0o600)?;

    let shutdown = CancellationToken::new();
    let accept_shutdown = shutdown.clone();
    let task = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = accept_shutdown.cancelled() => break,
                accepted = listener.accept() => {
                    match accepted {
                        Ok((stream, _addr)) => {
                            let gateway = Gateway::new(Arc::clone(&host));
                            tokio::spawn(async move {
                                match gateway.serve(stream).await {
                                    Ok(service) => {
                                        if let Err(err) = service.waiting().await {
                                            tracing::warn!(error = %err, "MCP gateway connection ended");
                                        }
                                    }
                                    Err(err) => tracing::warn!(error = %err, "MCP gateway handshake failed"),
                                }
                            });
                        }
                        Err(err) => {
                            tracing::warn!(error = %err, "MCP gateway accept failed");
                        }
                    }
                }
            }
        }
    });

    Ok(GatewayServer {
        path,
        shutdown,
        task,
    })
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
}
