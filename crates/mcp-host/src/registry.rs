//! The server registry: ids, tool namespacing, and catalog assembly.
//!
//! A registry entry is one mounted server and the tool list it declared when it
//! was mounted. The catalog is assembled from those declarations, never by
//! asking a server on every `tools/list`: a crashed server must disappear from
//! the catalog immediately, not after a timeout.

use std::sync::Arc;

use harness_ipc::WireError;
use rmcp::model::Tool;
use rmcp::service::RunningService;
use rmcp::RoleClient;
use tokio::sync::RwLock;

use crate::handle::ServerHandle;

/// A validated server id. Lowercase, no dot, no empty string.
///
/// The id is half of every tool name (`server.tool`), so a dot in it would make
/// a tool name ambiguous.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ServerId(String);

impl ServerId {
    /// Validates a server id. `InvalidArgument` on a shape the namespace cannot
    /// represent.
    pub fn new(raw: impl Into<String>) -> Result<Self, WireError> {
        let raw = raw.into();
        if raw.is_empty() {
            return Err(WireError::invalid_argument("a server id must not be empty"));
        }
        if raw.contains('.') {
            return Err(WireError::invalid_argument(format!(
                "the server id {raw:?} contains a dot, which would make `server.tool` ambiguous"
            )));
        }
        if !raw
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        {
            return Err(WireError::invalid_argument(format!(
                "the server id {raw:?} must be lowercase ASCII letters, digits, `_`, or `-`"
            )));
        }
        Ok(Self(raw))
    }

    /// The id as it appears in a tool name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ServerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The two halves of an aggregated tool name, `server.tool`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolKey {
    /// Which server owns the tool.
    pub server: ServerId,
    /// The bare tool name that server declared.
    pub tool: String,
}

impl ToolKey {
    /// Splits `server.tool`. A name without exactly one dot is `ToolNotFound`:
    /// the caller asked for a tool that cannot exist in this namespace.
    pub fn parse(name: &str) -> Result<Self, WireError> {
        let Some((server, tool)) = name.split_once('.') else {
            return Err(WireError::tool_not_found(name));
        };
        if tool.is_empty() || tool.contains('.') {
            return Err(WireError::tool_not_found(name));
        }
        let server = ServerId::new(server).map_err(|_| WireError::tool_not_found(name))?;
        Ok(Self {
            server,
            tool: tool.to_string(),
        })
    }

    /// The aggregated name, `server.tool`.
    pub fn aggregate_name(&self) -> String {
        format!("{}.{}", self.server, self.tool)
    }
}

/// A mounted server and the tools it declared at mount time.
struct MountedServer {
    id: ServerId,
    handle: ServerHandle,
    tools: Vec<Tool>,
}

impl MountedServer {
    /// The catalog entries this server contributes, namespaced `server.tool`.
    fn catalog(&self) -> Vec<Tool> {
        self.tools
            .iter()
            .map(|tool| {
                let mut tool = tool.clone();
                tool.name = format!("{}.{}", self.id, tool.name).into();
                tool
            })
            .collect()
    }
}

/// What a dispatched call needs: the live client and the server's own tool name.
pub struct Dispatch {
    /// The client half of the mount.
    pub service: Arc<RunningService<RoleClient, ()>>,
    /// The name the server declared, without the namespace prefix.
    pub tool: String,
}

/// Every mounted server, behind one lock.
#[derive(Default)]
pub struct Registry {
    servers: RwLock<Vec<MountedServer>>,
}

impl Registry {
    /// An empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a server with this id is mounted.
    pub async fn contains(&self, id: &ServerId) -> bool {
        self.servers
            .read()
            .await
            .iter()
            .any(|server| &server.id == id)
    }

    /// Adds a server. A duplicate id is refused rather than replacing a live
    /// mount: a tool name that silently changes owner is worse than a failure.
    pub async fn insert(
        &self,
        id: ServerId,
        handle: ServerHandle,
        tools: Vec<Tool>,
    ) -> Result<(), WireError> {
        let mut servers = self.servers.write().await;
        if servers.iter().any(|server| server.id == id) {
            return Err(WireError::invalid_argument(format!(
                "an MCP server named `{id}` is already registered"
            )));
        }
        servers.push(MountedServer { id, handle, tools });
        Ok(())
    }

    /// The aggregated catalog, in registration order.
    ///
    /// Closed servers are dropped first, so a catalog read never offers a tool
    /// whose server has already died.
    pub async fn catalog(&self) -> Vec<Tool> {
        let mut servers = self.servers.write().await;
        servers.retain(|server| {
            if server.handle.is_closed() {
                server.handle.abort();
                false
            } else {
                true
            }
        });
        servers.iter().flat_map(MountedServer::catalog).collect()
    }

    /// Removes one server by id. Returns whether it was registered.
    pub async fn remove(&self, id: &ServerId) -> bool {
        let mut servers = self.servers.write().await;
        let Some(index) = servers.iter().position(|server| &server.id == id) else {
            return false;
        };
        let server = servers.remove(index);
        server.handle.close();
        true
    }

    /// Resolves `server.tool` to a live client.
    ///
    /// A server that is gone is pruned here, so the next `tools/list` no longer
    /// offers its tools. That is the difference between `ToolNotFound` (the tool
    /// is not in the live catalog) and `ServerUnavailable` (the server exists but
    /// cannot answer right now).
    pub async fn dispatch(&self, key: &ToolKey) -> Result<Dispatch, WireError> {
        let mut servers = self.servers.write().await;
        let Some(index) = servers.iter().position(|server| server.id == key.server) else {
            return Err(WireError::tool_not_found(&key.aggregate_name()));
        };
        if servers[index].handle.is_closed() {
            let server = servers.remove(index);
            let id = server.id.clone();
            server.handle.abort();
            return Err(WireError::server_unavailable(id.as_str()));
        }
        if !servers[index]
            .tools
            .iter()
            .any(|tool| tool.name == key.tool.as_str())
        {
            return Err(WireError::tool_not_found(&key.aggregate_name()));
        }
        Ok(Dispatch {
            service: Arc::clone(servers[index].handle.service()),
            tool: key.tool.clone(),
        })
    }

    /// Removes closed servers. Returns the ids that disappeared.
    pub async fn prune(&self) -> Vec<ServerId> {
        let mut servers = self.servers.write().await;
        let mut removed = Vec::new();
        servers.retain(|server| {
            if server.handle.is_closed() {
                server.handle.abort();
                removed.push(server.id.clone());
                false
            } else {
                true
            }
        });
        removed
    }

    /// Stops every server task. The registry is empty afterwards.
    pub async fn shutdown(&self) {
        let mut servers = self.servers.write().await;
        for server in servers.drain(..) {
            server.handle.abort();
        }
    }
}
