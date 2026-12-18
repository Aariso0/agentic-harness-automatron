//! End-to-end proof of the model-facing path.
//!
//! One process, three real pieces:
//!
//! 1. `run_ipc_server` on a real Unix socket, with the fixture backend.
//! 2. `automatron-mcp` serving MCP over an in-memory duplex transport.
//! 3. A real `rmcp` client calling the four tools.
//!
//! Nothing is stubbed between the MCP tool handler and the daemon's
//! `Introspector`: the request is serialized, written to the socket, walked,
//! serialized back, and decoded by the MCP server.

use std::error::Error;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use automatron_mcp::{AutomatronMcp, HarnessClient};
use fs_permission_gate::ipc::{run_ipc_server, UiService};
use fs_permission_gate::{
    AllowList, AllowListConfig, AuditLoggerSync, AutomatedConsentHandler, FsPermissionGate,
    PasswordVault, SecretManager,
};
use rmcp::model::CallToolRequestParams;
use rmcp::ServiceExt;

type TestResult = Result<(), Box<dyn Error + Send + Sync>>;

fn temp_socket_path() -> String {
    std::path::PathBuf::from("/tmp")
        .join(format!("automatron-mcp-e2e-{}.sock", uuid::Uuid::new_v4()))
        .to_string_lossy()
        .to_string()
}

fn temp_audit_path() -> std::path::PathBuf {
    std::env::temp_dir()
        .join(format!("automatron-mcp-e2e-{}", uuid::Uuid::new_v4()))
        .join("audit.log")
}

fn gate() -> FsPermissionGate {
    let audit_path = temp_audit_path();
    if let Some(parent) = audit_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let audit = Arc::new(AuditLoggerSync::new(&audit_path).expect("create audit logger"));
    let consent = Arc::new(AutomatedConsentHandler::new(true, None));
    let vault: Arc<dyn SecretManager> = Arc::new(PasswordVault::new(None));

    FsPermissionGate::new(
        AllowList::from_config(AllowListConfig::default()),
        audit,
        consent,
        vault,
        None,
    )
}

/// Waits until the daemon has bound its socket. The daemon reports bind
/// failures by returning from its task, which the caller checks after the
/// timeout.
async fn wait_for_socket(path: &str) {
    for _ in 0..200 {
        if Path::new(path).exists() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the daemon did not bind {path:?} within 2s");
}

fn structured(result: &rmcp::model::CallToolResult) -> &serde_json::Value {
    result
        .structured_content
        .as_ref()
        .expect("tool returned structured content")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mcp_tools_round_trip_through_the_real_daemon() -> TestResult {
    let socket = temp_socket_path();
    let (consent_tx, consent_rx) = tokio::sync::mpsc::channel(8);

    let service = Arc::new(UiService::with_backend(
        backend_fixture::demo_tree(),
        "fixture",
    ));
    let daemon_socket = socket.clone();
    let daemon = tokio::spawn(async move {
        run_ipc_server(&daemon_socket, Arc::new(gate()), consent_rx, service).await
    });

    wait_for_socket(&socket).await;

    let tool_server = AutomatronMcp::new(HarnessClient::new(socket.clone()));
    let (server_transport, client_transport) = tokio::io::duplex(1 << 20);
    let server = tokio::spawn(async move {
        tool_server.serve(server_transport).await?.waiting().await?;
        Ok::<(), Box<dyn Error + Send + Sync>>(())
    });

    let client = ().serve(client_transport).await?;

    // ── The tool surface the model sees ────────────────────────────────────
    let tools = client.list_tools(None).await?;
    let mut names: Vec<String> = tools
        .tools
        .iter()
        .map(|tool| tool.name.to_string())
        .collect();
    names.sort();
    assert_eq!(
        names,
        vec![
            "doctor",
            "find_element",
            "get_session_status",
            "get_ui_tree",
            "invalidate",
        ]
    );

    let status = client
        .call_tool(CallToolRequestParams::new("get_session_status"))
        .await?;
    assert_eq!(status.is_error, Some(false));
    let status = structured(&status);
    assert_eq!(status["running"], true);
    assert_eq!(status["ui_attached"], false);
    assert!(status["scope"].is_array());

    // ── get_ui_tree: the whole fixture, as structured content ─────────────
    let tree = client
        .call_tool(CallToolRequestParams::new("get_ui_tree"))
        .await?;
    assert_eq!(tree.is_error, Some(false));
    let tree = structured(&tree);
    assert!(tree["revision"].as_u64().expect("revision") > 0);
    let nodes = tree["nodes"].as_array().expect("nodes");
    assert!(!nodes.is_empty());
    assert!(nodes.iter().any(|node| node["n"].as_str() == Some("Save")));

    // ── find_element: targeted lookup, with a fresh revision ───────────────
    let mut arguments = serde_json::Map::new();
    arguments.insert(
        "query".to_string(),
        serde_json::Value::String("button[name='Save']".to_string()),
    );
    let found = client
        .call_tool(CallToolRequestParams::new("find_element").with_arguments(arguments))
        .await?;
    assert_eq!(found.is_error, Some(false));
    let found = structured(&found);
    assert_eq!(found["matched"].as_array().expect("matched").len(), 1);
    assert!(found["revision"].as_u64().expect("revision") > 0);

    // ── A malformed selector is an error, not an empty success ────────────
    let mut bad = serde_json::Map::new();
    bad.insert(
        "query".to_string(),
        serde_json::Value::String("button[name=".to_string()),
    );
    let malformed = client
        .call_tool(CallToolRequestParams::new("find_element").with_arguments(bad))
        .await?;
    assert_eq!(malformed.is_error, Some(true));
    let malformed = structured(&malformed);
    assert_eq!(malformed["code"], "InvalidQuery");
    assert_eq!(malformed["retryable"], false);

    // ── invalidate: advances the revision ─────────────────────────────────
    let invalidated = client
        .call_tool(CallToolRequestParams::new("invalidate"))
        .await?;
    assert_eq!(invalidated.is_error, Some(false));
    assert!(
        structured(&invalidated)["revision"]
            .as_u64()
            .expect("revision")
            > 0
    );

    // ── doctor: the backend answers ───────────────────────────────────────
    let doctor = client
        .call_tool(CallToolRequestParams::new("doctor"))
        .await?;
    assert_eq!(doctor.is_error, Some(false));
    assert_eq!(structured(&doctor)["ok"], true);

    client.cancel().await?;
    daemon.abort();
    server.abort();
    drop(consent_tx);
    let _ = std::fs::remove_file(&socket);

    Ok(())
}

/// The daemon outlives its clients: the MCP server may disconnect between
/// turns and a later call still works. This is the property that made the MCP
/// server stateless and the daemon long-lived.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn daemon_still_answers_after_a_client_disconnects() -> TestResult {
    let socket = temp_socket_path();
    let (consent_tx, consent_rx) = tokio::sync::mpsc::channel(8);

    let service = Arc::new(UiService::with_backend(
        backend_fixture::demo_tree(),
        "fixture",
    ));
    let daemon_socket = socket.clone();
    let daemon = tokio::spawn(async move {
        run_ipc_server(&daemon_socket, Arc::new(gate()), consent_rx, service).await
    });

    wait_for_socket(&socket).await;

    // First client: one call, then disconnect.
    let first = HarnessClient::new(socket.clone());
    let response = first
        .call(harness_ipc::UiRequest::Ping)
        .await
        .expect("first client");
    assert_eq!(response, harness_ipc::UiResponse::Pong);

    // Second client: the daemon kept its cache and revision counter.
    let second = HarnessClient::new(socket.clone());
    let response = second
        .call(harness_ipc::UiRequest::GetUiTree {
            root_id: None,
            include_collapsed: false,
        })
        .await
        .expect("second client");
    let harness_ipc::UiResponse::GetUiTree { tree } = response else {
        panic!("wrong response variant");
    };
    assert!(!tree.nodes.is_empty());

    daemon.abort();
    drop(consent_tx);
    let _ = std::fs::remove_file(&socket);

    Ok(())
}
