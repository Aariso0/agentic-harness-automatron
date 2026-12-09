//! `mcp-host` — the connector.
//!
//! Every MCP server the product ships is mounted here and presented to the agent
//! as **one** aggregated endpoint. The host owns the registry, the `server.tool`
//! namespace, the catalog, and the permission hook in front of every dispatch.
//! It does not reason: it routes, gates, and reports.
//!
//! ```text
//! agent ──mcp.sock──► Gateway ──► Registry ──► first-party server (in-process)
//!                        │
//!                        └─ PolicyHook ──► fs-permission-gate (daemon)
//! ```
//!
//! The two rules that keep it honest:
//!
//! 1. A call with no policy decision is impossible: [`McpHost::new`] requires a
//!    [`PolicyHook`].
//! 2. A populated catalog is never trusted over a live transport: a closed
//!    server is pruned before it can be called.

pub mod handle;
pub mod policy;
pub mod registry;

#[cfg(unix)]
pub mod gateway;

#[cfg(unix)]
pub use gateway::{serve_gateway, Gateway, GatewayServer};
pub use policy::{AllowListPolicy, Decision, PolicyHook, Risk, ToolCall};
pub use registry::{Registry, ServerId, ToolKey};

use std::sync::Arc;
use std::time::Duration;

use harness_ipc::{ToolEvent, ToolPhase, WireError};
use rmcp::model::{CallToolRequestParams, CallToolResult, Tool};
use rmcp::ServerHandler;
use tokio::sync::broadcast;
use tokio_util::sync::CancellationToken;

pub const DEFAULT_CALL_DEADLINE: Duration = Duration::from_secs(30);

pub struct McpHost {
    registry: Registry,
    policy: Arc<dyn PolicyHook>,
    events: Option<broadcast::Sender<ToolEvent>>,
    deadline: Duration,
}

impl McpHost {
    pub fn new(policy: Arc<dyn PolicyHook>) -> Self {
        Self {
            registry: Registry::new(),
            policy,
            events: None,
            deadline: DEFAULT_CALL_DEADLINE,
        }
    }

    pub fn with_deadline(mut self, deadline: Duration) -> Self {
        self.deadline = deadline;
        self
    }

    pub fn with_event_sink(mut self, events: broadcast::Sender<ToolEvent>) -> Self {
        self.events = Some(events);
        self
    }

    pub async fn mount_in_process<H>(&self, id: &str, handler: H) -> Result<(), WireError>
    where
        H: ServerHandler,
    {
        let id = ServerId::new(id)?;
        if self.registry.contains(&id).await {
            return Err(WireError::invalid_argument(format!(
                "an MCP server named `{id}` is already registered"
            )));
        }
        let handle = handle::ServerHandle::mount_in_process(handler).await?;
        let tools = handle.tools().await?;
        self.registry.insert(id, handle, tools).await
    }

    pub async fn catalog(&self) -> Vec<Tool> {
        self.registry.catalog().await
    }

    pub async fn call(
        &self,
        request: CallToolRequestParams,
        cancellation: Option<CancellationToken>,
    ) -> CallToolResult {
        let name = request.name.to_string();
        let key = match ToolKey::parse(&name) {
            Ok(key) => key,
            Err(err) => return tool_error(&err),
        };

        let dispatch = match self.registry.dispatch(&key).await {
            Ok(dispatch) => dispatch,
            Err(err) => return tool_error(&err),
        };

        let decision = self.policy.authorize(&ToolCall {
            server: key.server.as_str(),
            tool: &key.tool,
            arguments: request.arguments.as_ref(),
        });
        if let Decision::Deny(err) = decision {
            return tool_error(&err);
        }

        self.emit(ToolEvent {
            task_id: None,
            server: key.server.to_string(),
            tool: key.tool.clone(),
            phase: ToolPhase::Started,
            ok: None,
            error: None,
        });

        let mut inner = CallToolRequestParams::new(dispatch.tool);
        inner.arguments = request.arguments;

        let cancellation = cancellation.unwrap_or_default();
        let outcome = tokio::select! {
            _ = cancellation.cancelled() => Err(WireError::cancelled()),
            result = tokio::time::timeout(self.deadline, dispatch.service.call_tool(inner)) => {
                match result {
                    Err(_) => Err(WireError::timed_out(self.deadline.as_secs())),
                    Ok(Ok(result)) => Ok(result),
                    Ok(Err(err)) => Err(WireError::coded(
                        "ServerUnavailable",
                        format!("the server `{}` failed the call: {err}", key.server),
                        true,
                    )),
                }
            }
        };

        match outcome {
            Ok(result) => {
                self.emit(ToolEvent {
                    task_id: None,
                    server: key.server.to_string(),
                    tool: key.tool.clone(),
                    phase: ToolPhase::Finished,
                    ok: Some(result.is_error != Some(true)),
                    error: None,
                });
                result
            }
            Err(err) => {
                self.emit(ToolEvent {
                    task_id: None,
                    server: key.server.to_string(),
                    tool: key.tool.clone(),
                    phase: ToolPhase::Finished,
                    ok: Some(false),
                    error: Some(err.clone()),
                });
                tool_error(&err)
            }
        }
    }

    pub async fn prune_dead(&self) -> Vec<String> {
        self.registry
            .prune()
            .await
            .into_iter()
            .map(|id| id.as_str().to_string())
            .collect()
    }

    pub async fn unmount(&self, id: &str) -> bool {
        let Ok(id) = ServerId::new(id) else {
            return false;
        };
        self.registry.remove(&id).await
    }

    pub async fn shutdown(&self) {
        self.registry.shutdown().await;
    }

    fn emit(&self, event: ToolEvent) {
        if let Some(sender) = &self.events {
            let _ = sender.send(event);
        }
    }
}

fn tool_error(error: &WireError) -> CallToolResult {
    match serde_json::to_value(error) {
        Ok(value) => CallToolResult::structured_error(value),
        Err(_) => CallToolResult::structured_error(serde_json::json!({
            "code": "Internal",
            "message": error.message,
            "retryable": false,
        })),
    }
}
