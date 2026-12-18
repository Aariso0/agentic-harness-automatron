//! `automatron-mcp` — the model-facing MCP server for the harness.
//!
//! A **stateless translator**: MCP in, harness IPC out. It owns no cache, no
//! revision counter, no tree logic, and no permission logic. The daemon owns
//! all five (see `modules/finalizer.md`, "the MCP server is a client of the
//! daemon").
//!
//! stdout carries JSON-RPC and nothing else. Every log goes to stderr.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use harness_ipc::{UiRequest, UiResponse, WireError};
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_handler, tool_router, ServerHandler};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// How long one tool call waits for the daemon. A UI walk is milliseconds on a
/// healthy backend; this bound turns "the daemon is wedged" into a typed,
/// retryable error instead of a hung model turn.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// The default endpoint, matching `automatron-harness`.
#[cfg(unix)]
pub fn default_endpoint() -> String {
    "/tmp/automatron-harness.sock".to_string()
}

/// The default endpoint, matching `automatron-harness`.
#[cfg(windows)]
pub fn default_endpoint() -> String {
    r"\\.\pipe\automatron-harness".to_string()
}

/// A client of the harness daemon's request/response channel.
///
/// One connection per call: the MCP server is stateless and must survive a
/// daemon restart. The cost is one local socket connect, far below the cost of
/// a walk.
#[derive(Debug, Clone)]
pub struct HarnessClient {
    endpoint: String,
    next_id: Arc<AtomicU64>,
}

impl HarnessClient {
    /// Creates a client for an explicit endpoint (a Unix socket path or a
    /// Windows named-pipe name).
    pub fn new(endpoint: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
            next_id: Arc::new(AtomicU64::new(1)),
        }
    }

    /// Creates a client from `AUTOMATRON_HARNESS_SOCKET`, falling back to the
    /// daemon's default endpoint.
    pub fn from_env() -> Self {
        let endpoint =
            std::env::var("AUTOMATRON_HARNESS_SOCKET").unwrap_or_else(|_| default_endpoint());
        Self::new(endpoint)
    }

    /// The endpoint this client connects to.
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// Sends one request and awaits the matching response.
    pub async fn call(&self, request: UiRequest) -> Result<UiResponse, WireError> {
        match tokio::time::timeout(REQUEST_TIMEOUT, self.call_inner(request)).await {
            Ok(result) => result,
            Err(_) => Err(WireError {
                code: "Timeout".to_string(),
                message: format!(
                    "the harness daemon at {:?} did not answer within {}s",
                    self.endpoint,
                    REQUEST_TIMEOUT.as_secs()
                ),
                retryable: true,
                detail: None,
            }),
        }
    }

    async fn call_inner(&self, request: UiRequest) -> Result<UiResponse, WireError> {
        let id = format!(
            "mcp-{}-{}",
            std::process::id(),
            self.next_id.fetch_add(1, Ordering::Relaxed)
        );

        let mut stream = connect(&self.endpoint).await.map_err(|err| {
            WireError::backend_unavailable(format!(
                "the harness daemon is not reachable at {:?}: {err}. \
                 Start the daemon with `cargo run --bin automatron-harness` \
                 and retry; this server does not spawn the daemon.",
                self.endpoint
            ))
        })?;

        let envelope = json!({
            "type": "request",
            "id": id,
            "request": request,
        });
        let mut line = serde_json::to_string(&envelope)
            .map_err(|err| WireError::internal(format!("encode request: {err}")))?;
        line.push('\n');

        stream
            .write_all(line.as_bytes())
            .await
            .map_err(|err| WireError::backend_unavailable(format!("write to daemon: {err}")))?;
        stream
            .flush()
            .await
            .map_err(|err| WireError::backend_unavailable(format!("flush to daemon: {err}")))?;

        let mut reader = BufReader::new(stream);
        let mut response_line = String::new();

        loop {
            response_line.clear();
            let read = reader.read_line(&mut response_line).await.map_err(|err| {
                WireError::backend_unavailable(format!("read from daemon: {err}"))
            })?;
            if read == 0 {
                return Err(WireError::backend_unavailable(
                    "the harness daemon closed the connection before answering",
                ));
            }

            let value: Value = match serde_json::from_str(response_line.trim()) {
                Ok(value) => value,
                Err(_) => continue,
            };

            // Broadcasts (state changes, consent prompts, tool events) do not
            // carry our id, so they are skipped rather than mistaken for the
            // answer.
            if value.get("id").and_then(Value::as_str) != Some(id.as_str()) {
                continue;
            }

            match value.get("type").and_then(Value::as_str) {
                Some("response") => {
                    let payload = value.get("result").cloned().ok_or_else(|| {
                        WireError::internal("daemon response has no `result` field")
                    })?;
                    let response: UiResponse = serde_json::from_value(payload)
                        .map_err(|err| WireError::internal(format!("decode response: {err}")))?;
                    return Ok(response);
                }
                Some("response_error") => {
                    let payload = value
                        .get("error")
                        .cloned()
                        .ok_or_else(|| WireError::internal("daemon error has no `error` field"))?;
                    let error: WireError = serde_json::from_value(payload)
                        .map_err(|err| WireError::internal(format!("decode error: {err}")))?;
                    return Err(error);
                }
                _ => continue,
            }
        }
    }
}

/// Parameters for `get_ui_tree`.
///
/// A narrow projection of the facade's options: the model may scope the walk,
/// but it must not choose the tree budget — the harness owns that bound.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetUiTreeParams {
    /// Structural id from a previous snapshot. Omit for the whole desktop.
    #[serde(default)]
    pub root_id: Option<String>,
    /// Include children of collapsed menus/trees. Defaults to false.
    #[serde(default)]
    pub include_collapsed: Option<bool>,
}

/// Parameters for `find_element`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct FindElementParams {
    /// Selector, e.g. `button[name='Save']` or `window > group button`.
    pub query: String,
    /// Maximum number of matches. Defaults to 50; 0 means unlimited.
    #[serde(default)]
    pub limit: Option<usize>,
    /// Structural id from a previous snapshot to scope the search.
    #[serde(default)]
    pub root_id: Option<String>,
}

/// The MCP tool server.
#[derive(Clone)]
pub struct AutomatronMcp {
    client: HarnessClient,
    tool_router: ToolRouter<Self>,
}

impl AutomatronMcp {
    /// Builds the server over a daemon client.
    pub fn new(client: HarnessClient) -> Self {
        Self {
            client,
            tool_router: Self::tool_router(),
        }
    }

    /// The daemon client (used by tests).
    pub fn client(&self) -> &HarnessClient {
        &self.client
    }
}

#[tool_router]
impl AutomatronMcp {
    /// Returns the current UI tree as a flat, id-addressed snapshot.
    #[tool(
        name = "get_ui_tree",
        description = "Return a structured snapshot of the current desktop UI: every visible \
                       node with its role, accessible name, bounds, state, and structural id. \
                       Read-only. Expensive; prefer find_element for targeted lookups."
    )]
    async fn get_ui_tree(&self, Parameters(params): Parameters<GetUiTreeParams>) -> CallToolResult {
        let request = UiRequest::GetUiTree {
            root_id: params.root_id,
            include_collapsed: params.include_collapsed.unwrap_or(false),
        };

        match self.client.call(request).await {
            Ok(UiResponse::GetUiTree { tree }) => structured(&tree),
            Ok(other) => unexpected("get_ui_tree", &other),
            Err(err) => error_result(&err),
        }
    }

    /// Finds elements matching a selector and returns them with their ancestors.
    #[tool(
        name = "find_element",
        description = "Find UI elements by role, id, and accessible name, e.g. \
                       `button[name='Save']`, `text_field[name^='Search']`, or \
                       `window > group button`. Returns the matching nodes plus their ancestor \
                       chain. Read-only. This is the cheap path and the preferred way to locate \
                       a control; a malformed selector is an error, not an empty result."
    )]
    async fn find_element(
        &self,
        Parameters(params): Parameters<FindElementParams>,
    ) -> CallToolResult {
        let request = UiRequest::FindElement {
            query: params.query,
            limit: params.limit.unwrap_or_else(harness_ipc::default_limit),
            root_id: params.root_id,
        };

        match self.client.call(request).await {
            Ok(UiResponse::FindElement { result }) => structured(&result),
            Ok(other) => unexpected("find_element", &other),
            Err(err) => error_result(&err),
        }
    }

    /// Drops the cached snapshot, forcing the next read to walk the live tree.
    #[tool(
        name = "invalidate",
        description = "Invalidate the cached UI snapshot and return the new revision. Call this \
                       after any action that may have changed the screen, then re-read."
    )]
    async fn invalidate(&self) -> CallToolResult {
        match self.client.call(UiRequest::Invalidate).await {
            Ok(UiResponse::Invalidate { revision }) => CallToolResult::structured(json!({
                "revision": revision
            })),
            Ok(other) => unexpected("invalidate", &other),
            Err(err) => error_result(&err),
        }
    }

    /// Reports platform and backend prerequisites.
    #[tool(
        name = "doctor",
        description = "Report whether the accessibility layer and the selected backend are \
                       reachable, with one check per prerequisite. Read-only."
    )]
    async fn doctor(&self) -> CallToolResult {
        match self.client.call(UiRequest::Doctor).await {
            Ok(UiResponse::Doctor { report }) => structured(&report),
            Ok(other) => unexpected("doctor", &other),
            Err(err) => error_result(&err),
        }
    }

    /// Returns the current session state and whether the desktop UI is attached.
    #[tool(
        name = "get_session_status",
        description = "Return whether the daemon session is active, whether a desktop UI is \
                       attached, and the session's configured path scope. Read-only; this tool \
                       does not start, stop, or supervise the daemon."
    )]
    async fn get_session_status(&self) -> CallToolResult {
        match self.client.call(UiRequest::GetSessionStatus).await {
            Ok(UiResponse::GetSessionStatus {
                running,
                ui_attached,
                scope,
            }) => CallToolResult::structured(json!({
                "running": running,
                "ui_attached": ui_attached,
                "scope": scope,
            })),
            Ok(other) => unexpected("get_session_status", &other),
            Err(err) => error_result(&err),
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for AutomatronMcp {}

/// Wraps a successful payload as MCP structured content.
fn structured<T: serde::Serialize>(value: &T) -> CallToolResult {
    match serde_json::to_value(value) {
        Ok(value) => CallToolResult::structured(value),
        Err(err) => CallToolResult::structured_error(json!({
            "code": "Internal",
            "message": format!("could not serialize the daemon response: {err}"),
            "retryable": false,
        })),
    }
}

/// A typed failure is never an empty result: the model sees `isError` plus the
/// protocol error body.
fn error_result(error: &WireError) -> CallToolResult {
    match serde_json::to_value(error) {
        Ok(value) => CallToolResult::structured_error(value),
        Err(_) => CallToolResult::structured_error(json!({
            "code": "Internal",
            "message": error.message,
            "retryable": false,
        })),
    }
}

/// A daemon response for a different tool is a wiring bug, not a client error.
fn unexpected(tool: &str, response: &UiResponse) -> CallToolResult {
    error_result(&WireError::internal(format!(
        "daemon returned an unexpected response for `{tool}`: {response:?}"
    )))
}

#[cfg(unix)]
async fn connect(endpoint: &str) -> std::io::Result<tokio::net::UnixStream> {
    tokio::net::UnixStream::connect(endpoint).await
}

#[cfg(windows)]
async fn connect(
    endpoint: &str,
) -> std::io::Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    use tokio::net::windows::named_pipe::ClientOptions;

    const ERROR_PIPE_BUSY: i32 = 231;
    loop {
        match ClientOptions::new().open(endpoint) {
            Ok(client) => return Ok(client),
            Err(err) if err.raw_os_error() == Some(ERROR_PIPE_BUSY) => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(err) => return Err(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_ui_tree_schema_omits_the_internal_budget() {
        let schema = serde_json::to_value(rmcp::schemars::schema_for!(GetUiTreeParams))
            .expect("schema serializes");
        let properties = schema
            .get("properties")
            .and_then(Value::as_object)
            .expect("object properties");
        assert!(properties.contains_key("root_id"));
        assert!(properties.contains_key("include_collapsed"));
        assert!(!properties.contains_key("budget"));
        assert!(!properties.contains_key("max_nodes"));
    }

    #[test]
    fn find_element_requires_a_query() {
        let schema = serde_json::to_value(rmcp::schemars::schema_for!(FindElementParams))
            .expect("schema serializes");
        let required = schema
            .get("required")
            .and_then(Value::as_array)
            .expect("required array");
        assert!(required.iter().any(|value| value == "query"));
        assert!(!required.iter().any(|value| value == "limit"));
    }

    #[test]
    fn find_element_params_deserialize_without_a_limit() {
        let params: FindElementParams =
            serde_json::from_value(json!({ "query": "button" })).expect("params");
        assert_eq!(params.limit, None);
        assert_eq!(params.query, "button");
    }

    #[test]
    fn typed_errors_become_structured_errors() {
        let result = error_result(&WireError::invalid_argument("bad root_id"));
        assert_eq!(result.is_error, Some(true));
        let body = result.structured_content.expect("structured body");
        assert_eq!(body["code"], "InvalidArgument");
        assert_eq!(body["retryable"], false);
    }

    #[test]
    fn default_endpoint_matches_the_daemon() {
        assert!(default_endpoint().contains("automatron-harness"));
    }
}
