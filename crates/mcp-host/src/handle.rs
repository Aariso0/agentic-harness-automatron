//! How the host reaches one server.
//!
//! Only `InProcess` exists today. First-party servers are `rmcp` servers mounted
//! over a `tokio::io::duplex` pair: the server half runs in a task, the client
//! half is what the gateway calls. Sandboxed children (`rmcp`'s
//! `transport-child-process`) and remote HTTP servers add variants here when
//! their modules land; they are not stubs in this file, because a variant with
//! no implementation is a promise, not a design.

use std::sync::{Arc, Mutex};

use harness_ipc::WireError;
use rmcp::model::{ListToolsResult, PaginatedRequestParams, Tool};
use rmcp::service::RunningService;
use rmcp::{RoleClient, ServerHandler, ServiceExt};
use tokio::task::JoinHandle;

/// One mounted server.
#[derive(Clone)]
pub enum ServerHandle {
    /// A first-party `rmcp` server in this process, reached over a duplex pair.
    InProcess(InProcessServer),
}

impl ServerHandle {
    /// Spawns `handler` as an `rmcp` server on a duplex pair and keeps the
    /// client half. The pair is in memory: no socket, no serialization hop
    /// outside the process.
    pub async fn mount_in_process<H>(handler: H) -> Result<Self, WireError>
    where
        H: ServerHandler,
    {
        let (server_transport, client_transport) = tokio::io::duplex(1 << 20);

        let task = tokio::spawn(async move {
            match handler.serve(server_transport).await {
                Ok(service) => {
                    if let Err(err) = service.waiting().await {
                        tracing::warn!(error = %err, "in-process MCP server task ended");
                    }
                }
                Err(err) => tracing::error!(error = %err, "in-process MCP server failed to start"),
            }
        });

        let service = ().serve(client_transport).await.map_err(|err| {
            WireError::internal(format!("in-process MCP client failed to initialize: {err}"))
        })?;

        Ok(Self::InProcess(InProcessServer {
            service: Arc::new(service),
            task: Arc::new(Mutex::new(Some(task))),
        }))
    }

    /// True once the transport closed or the service was cancelled.
    pub fn is_closed(&self) -> bool {
        match self {
            Self::InProcess(inner) => inner.service.is_closed(),
        }
    }

    /// Every tool the server declares, in wire order.
    pub async fn tools(&self) -> Result<Vec<Tool>, WireError> {
        match self {
            Self::InProcess(inner) => inner.list_all_tools().await,
        }
    }

    /// The client half, for dispatching a call.
    pub fn service(&self) -> &Arc<RunningService<RoleClient, ()>> {
        match self {
            Self::InProcess(inner) => &inner.service,
        }
    }

    /// Stops the server side. Safe to call more than once.
    pub fn abort(&self) {
        match self {
            Self::InProcess(inner) => inner.abort(),
        }
    }

    /// Cancels the in-flight service and stops the server task.
    ///
    /// Used by [`crate::McpHost::unmount`] and by the health sweep when a
    /// transport has already closed.
    pub fn close(&self) {
        match self {
            Self::InProcess(inner) => {
                inner.service.cancellation_token().cancel();
                inner.abort();
            }
        }
    }
}

/// The pieces of an in-process mount.
#[derive(Clone)]
pub struct InProcessServer {
    service: Arc<RunningService<RoleClient, ()>>,
    task: Arc<Mutex<Option<JoinHandle<()>>>>,
}

impl InProcessServer {
    /// Pages through `tools/list` so a server with many tools is not truncated
    /// at the first page.
    async fn list_all_tools(&self) -> Result<Vec<Tool>, WireError> {
        let mut tools = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let params = cursor
                .clone()
                .map(|cursor| PaginatedRequestParams::default().with_cursor(Some(cursor)));
            let ListToolsResult {
                tools: page,
                next_cursor,
                ..
            } = self
                .service
                .list_tools(params)
                .await
                .map_err(|err| WireError::internal(format!("tools/list failed: {err}")))?;
            tools.extend(page);
            match next_cursor {
                Some(next) => cursor = Some(next),
                None => return Ok(tools),
            }
        }
    }

    fn abort(&self) {
        if let Ok(mut task) = self.task.lock() {
            if let Some(task) = task.take() {
                task.abort();
            }
        }
    }
}
