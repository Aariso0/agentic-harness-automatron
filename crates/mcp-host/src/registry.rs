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

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ServerId(String);

impl ServerId {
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

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ServerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolKey {
    pub server: ServerId,
    pub tool: String,
}

impl ToolKey {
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

    pub fn aggregate_name(&self) -> String {
        format!("{}.{}", self.server, self.tool)
    }
}

struct MountedServer {
    id: ServerId,
    handle: ServerHandle,
    tools: Vec<Tool>,
}

impl MountedServer {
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

pub struct Dispatch {
    pub service: Arc<RunningService<RoleClient, ()>>,
    pub tool: String,
}

#[derive(Default)]
pub struct Registry {
    servers: RwLock<Vec<MountedServer>>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn contains(&self, id: &ServerId) -> bool {
        self.servers
            .read()
            .await
            .iter()
            .any(|server| &server.id == id)
    }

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

    pub async fn remove(&self, id: &ServerId) -> bool {
        let mut servers = self.servers.write().await;
        let Some(index) = servers.iter().position(|server| &server.id == id) else {
            return false;
        };
        let server = servers.remove(index);
        server.handle.close();
        true
    }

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

    pub async fn shutdown(&self) {
        let mut servers = self.servers.write().await;
        for server in servers.drain(..) {
            server.handle.abort();
        }
    }
}
