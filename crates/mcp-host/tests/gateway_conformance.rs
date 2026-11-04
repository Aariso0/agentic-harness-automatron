//! Conformance proof for the connector, against real `rmcp` peers.
//!
//! Nothing is mocked at the transport: each test mounts an actual `rmcp` server
//! over a duplex pair, and the last test connects an actual `rmcp` client to the
//! real Unix socket the gateway binds.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;
use std::time::Duration;

use harness_ipc::{ToolPhase, WireError};
use mcp_host::{
    serve_gateway, AllowListPolicy, Decision, McpHost, PolicyHook, ServerId, ToolCall, ToolKey,
};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, Implementation, ListToolsResult,
    ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use serde_json::{json, Value};
use tokio_util::sync::CancellationToken;

// ---------------------------------------------------------------------------
// A real MCP server used as the mounted fixture.
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct DemoTools;

impl DemoTools {
    fn schema() -> Arc<serde_json::Map<String, Value>> {
        Arc::new(
            json!({"type": "object", "properties": {}, "additionalProperties": true})
                .as_object()
                .unwrap()
                .clone(),
        )
    }
}

impl ServerHandler for DemoTools {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("demo-tools", "0.0.1"))
    }

    async fn list_tools(
        &self,
        _request: Option<rmcp::model::PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(vec![
            Tool::new("echo", "Echo the arguments back.", Self::schema()),
            Tool::new("boom", "Return a tool-level error.", Self::schema()),
            Tool::new("slow", "Sleep past a short deadline.", Self::schema()),
        ]))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let result = match request.name.as_ref() {
            "echo" => CallToolResult::structured(json!({
                "echoed": request.arguments.unwrap_or_default(),
            })),
            "boom" => CallToolResult::structured_error(json!({
                "code": "Internal",
                "message": "the fixture always fails",
                "retryable": false,
            })),
            "slow" => {
                tokio::time::sleep(Duration::from_millis(300)).await;
                CallToolResult::structured(json!({"slept": true}))
            }
            other => CallToolResult::structured_error(json!({
                "code": "ToolNotFound",
                "message": format!("no fixture tool {other:?}"),
                "retryable": false,
            })),
        };
        Ok(CallToolResponse::Complete(result))
    }
}

// ---------------------------------------------------------------------------
// Policies used by the tests.
// ---------------------------------------------------------------------------

/// Denies every call with a fixed code, to prove the hook runs before dispatch.
struct DenyEverything;

impl PolicyHook for DenyEverything {
    fn authorize(&self, call: &ToolCall<'_>) -> Decision {
        Decision::Deny(WireError::coded(
            "ConsentDenied",
            format!("a test policy denied `{}`", call.aggregate_name()),
            false,
        ))
    }
}

fn host(policy: Arc<dyn PolicyHook>) -> Arc<McpHost> {
    Arc::new(McpHost::new(policy))
}

fn allowlisted() -> AllowListPolicy {
    AllowListPolicy::new(["demo.echo", "demo.boom", "demo.slow"])
}

fn demo_call(tool: &str) -> CallToolRequestParams {
    CallToolRequestParams::new(format!("demo.{tool}"))
}

fn code(result: &CallToolResult) -> String {
    result.structured_content.as_ref().unwrap()["code"]
        .as_str()
        .unwrap()
        .to_string()
}

// ---------------------------------------------------------------------------
// Namespace and routing.
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn catalog_is_namespaced_and_routes_to_the_owning_server() {
    let host = host(Arc::new(allowlisted()));
    host.mount_in_process("demo", DemoTools).await.unwrap();

    let mut names: Vec<String> = host
        .catalog()
        .await
        .iter()
        .map(|tool| tool.name.to_string())
        .collect();
    names.sort();
    assert_eq!(names, vec!["demo.boom", "demo.echo", "demo.slow"]);

    let mut arguments = serde_json::Map::new();
    arguments.insert("value".to_string(), json!(42));
    let result = host
        .call(demo_call("echo").with_arguments(arguments), None)
        .await;
    assert_eq!(result.is_error, Some(false));
    let body = result.structured_content.unwrap();
    assert_eq!(body["echoed"]["value"], 42);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_tool_level_error_is_passed_through() {
    let host = host(Arc::new(allowlisted()));
    host.mount_in_process("demo", DemoTools).await.unwrap();

    let result = host.call(demo_call("boom"), None).await;
    assert_eq!(result.is_error, Some(true));
    assert_eq!(code(&result), "Internal");
}

// ---------------------------------------------------------------------------
// The gate.
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_denied_call_is_typed_and_never_reaches_the_server() {
    let host = host(Arc::new(DenyEverything));
    host.mount_in_process("demo", DemoTools).await.unwrap();

    let result = host.call(demo_call("echo"), None).await;
    assert_eq!(result.is_error, Some(true));
    assert_eq!(code(&result), "ConsentDenied");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_tool_outside_the_allowlist_is_refused() {
    let host = host(Arc::new(AllowListPolicy::new(["demo.echo"])));
    host.mount_in_process("demo", DemoTools).await.unwrap();

    assert_eq!(
        host.call(demo_call("echo"), None).await.is_error,
        Some(false)
    );
    assert_eq!(
        code(&host.call(demo_call("boom"), None).await),
        "ConsentDenied"
    );
}

// ---------------------------------------------------------------------------
// Address space.
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_tool_is_tool_not_found() {
    let host = host(Arc::new(allowlisted()));
    host.mount_in_process("demo", DemoTools).await.unwrap();

    // No dot: not a valid aggregated name.
    assert_eq!(
        code(&host.call(CallToolRequestParams::new("echo"), None).await),
        "ToolNotFound"
    );
    // Known server, unknown tool.
    assert_eq!(
        code(&host.call(demo_call("missing"), None).await),
        "ToolNotFound"
    );
    // Unknown server.
    assert_eq!(
        code(
            &host
                .call(CallToolRequestParams::new("nope.echo"), None)
                .await
        ),
        "ToolNotFound"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unmounting_a_server_removes_its_tools() {
    let host = host(Arc::new(allowlisted()));
    host.mount_in_process("demo", DemoTools).await.unwrap();
    assert_eq!(host.catalog().await.len(), 3);

    assert!(host.unmount("demo").await);
    assert!(host.catalog().await.is_empty());
    assert_eq!(
        code(&host.call(demo_call("echo"), None).await),
        "ToolNotFound"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_closed_handle_reports_closed() {
    use mcp_host::handle::ServerHandle;

    let handle = ServerHandle::mount_in_process(DemoTools).await.unwrap();
    assert_eq!(handle.tools().await.unwrap().len(), 3);
    assert!(!handle.is_closed());
    handle.close();
    assert!(handle.is_closed());
}

#[test]
fn tool_keys_are_strictly_two_halves() {
    assert_eq!(
        ToolKey::parse("ui.get_ui_tree").unwrap().aggregate_name(),
        "ui.get_ui_tree"
    );
    for bad in ["get_ui_tree", "ui.", "ui.a.b", ".echo", "UI.echo"] {
        let err = ToolKey::parse(bad).expect_err(bad);
        assert_eq!(err.code, "ToolNotFound", "for {bad:?}");
    }
    assert_eq!(ServerId::new("ui-v2_1").unwrap().as_str(), "ui-v2_1");
    assert!(ServerId::new("").is_err());
    assert!(ServerId::new("a.b").is_err());
    assert!(ServerId::new("Ui").is_err());
}

// ---------------------------------------------------------------------------
// Deadline and cancellation.
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_call_past_its_deadline_is_a_typed_timeout() {
    let host =
        Arc::new(McpHost::new(Arc::new(allowlisted())).with_deadline(Duration::from_millis(50)));
    host.mount_in_process("demo", DemoTools).await.unwrap();

    let started = std::time::Instant::now();
    let result = host.call(demo_call("slow"), None).await;
    assert_eq!(code(&result), "Timeout");
    assert!(started.elapsed() < Duration::from_millis(250));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancelled_call_returns_cancelled() {
    let host = host(Arc::new(allowlisted()));
    host.mount_in_process("demo", DemoTools).await.unwrap();

    let token = CancellationToken::new();
    token.cancel();
    let result = host.call(demo_call("slow"), Some(token)).await;
    assert_eq!(code(&result), "Cancelled");
}

// ---------------------------------------------------------------------------
// Events.
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_call_emits_started_and_finished_events() {
    let (events, mut seen) = tokio::sync::broadcast::channel(8);
    let host = Arc::new(McpHost::new(Arc::new(allowlisted())).with_event_sink(events));
    host.mount_in_process("demo", DemoTools).await.unwrap();

    host.call(demo_call("echo"), None).await;

    let started = seen.recv().await.unwrap();
    assert_eq!(started.phase, ToolPhase::Started);
    assert_eq!(started.server, "demo");
    assert_eq!(started.tool, "echo");

    let finished = seen.recv().await.unwrap();
    assert_eq!(finished.phase, ToolPhase::Finished);
    assert_eq!(finished.ok, Some(true));
}

// ---------------------------------------------------------------------------
// The real endpoint.
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_mcp_client_uses_the_gateway_over_the_unix_socket() {
    let host = host(Arc::new(allowlisted()));
    host.mount_in_process("demo", DemoTools).await.unwrap();

    let dir = std::env::temp_dir().join(format!("mcp-host-{}", std::process::id()));
    let socket = dir.join("mcp.sock");
    let gateway = serve_gateway(Arc::clone(&host), &socket).unwrap();

    let stream = tokio::net::UnixStream::connect(gateway.path())
        .await
        .unwrap();
    let client = ().serve(stream).await.unwrap();

    let mut names: Vec<String> = client
        .list_tools(None)
        .await
        .unwrap()
        .tools
        .iter()
        .map(|tool| tool.name.to_string())
        .collect();
    names.sort();
    assert_eq!(names, vec!["demo.boom", "demo.echo", "demo.slow"]);

    let mut arguments = serde_json::Map::new();
    arguments.insert("from".to_string(), json!("the socket"));
    let result = client
        .call_tool(CallToolRequestParams::new("demo.echo").with_arguments(arguments))
        .await
        .unwrap();
    assert_eq!(result.is_error, Some(false));
    assert_eq!(
        result.structured_content.unwrap()["echoed"]["from"],
        "the socket"
    );

    // A second bind on a live socket must refuse to steal it.
    let err = match serve_gateway(Arc::clone(&host), &socket) {
        Ok(_) => panic!("a second gateway stole a live socket"),
        Err(err) => err,
    };
    assert_eq!(err.kind(), std::io::ErrorKind::AddrInUse);

    client.cancel().await.unwrap();
    gateway.shutdown().await;
    assert!(!socket.exists());
    let _ = std::fs::remove_dir_all(&dir);
}
