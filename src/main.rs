use fs_permission_gate::ipc::UiService;
use fs_permission_gate::{
    AllowList, AllowListConfig, AuditLoggerSync, ChannelConsentBridge, FsPermissionGate,
    PasswordVault, SecretManager,
};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;

use automatron_mcp::{AutomatronMcp, HarnessClient};
use mcp_host::{AllowListPolicy, McpHost};

const OPERATOR_PASSWORD: &str = "secret123";

/// `$XDG_RUNTIME_DIR/automatron/mcp.sock`, falling back to `/tmp` when the
/// variable is unset (matching where the control socket already lives).
fn default_mcp_socket() -> PathBuf {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    runtime.join("automatron").join("mcp.sock")
}

fn vault() -> Arc<dyn SecretManager> {
    Arc::new(
        PasswordVault::new(Some(OPERATOR_PASSWORD.to_string()))
            .with_path_password("/vault", OPERATOR_PASSWORD),
    )
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // The connector reports through `tracing`. Without a subscriber those
    // events are dropped, and a gateway that fails silently is the one bug this
    // daemon must not have. `stderr` only: `stdout` carries the UI's wire.
    // WARN is the floor because `mcp-host` only emits warnings and errors, and
    // `rmcp` logs every handshake at INFO — which is noise, not evidence.
    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_max_level(tracing_subscriber::filter::LevelFilter::WARN)
        .with_ansi(std::io::stderr().is_terminal())
        .try_init();

    let args: Vec<String> = std::env::args().collect();

    #[cfg(windows)]
    let mut pipe_name = String::from(r"\\.\pipe\automatron-harness");
    #[cfg(not(windows))]
    let mut pipe_name = String::from("/tmp/automatron-harness.sock");

    // `fixture` is the default until a real platform backend implements
    // `UiBackend`; `none` disables UI introspection without disabling the
    // daemon. See `modules/ui-introspection.md`.
    let mut ui_backend = String::from("fixture");
    let mut mcp_socket = default_mcp_socket();

    let mut i = 1;
    while i < args.len() {
        if args[i] == "--pipe-name" && i + 1 < args.len() {
            pipe_name = args[i + 1].clone();
            i += 2;
        } else if args[i] == "--ui-backend" && i + 1 < args.len() {
            ui_backend = args[i + 1].clone();
            i += 2;
        } else if args[i] == "--mcp-socket" && i + 1 < args.len() {
            mcp_socket = PathBuf::from(&args[i + 1]);
            i += 2;
        } else {
            i += 1;
        }
    }

    let ui_service = match ui_backend.as_str() {
        "fixture" => Arc::new(UiService::with_backend(
            backend_fixture::demo_tree(),
            "fixture",
        )),
        "none" => Arc::new(UiService::disabled()),
        other => {
            return Err(
                format!("unknown --ui-backend {other:?}; expected `fixture` or `none`").into(),
            )
        }
    };

    println!("=== Automatron Security & Execution Harness ===");
    println!("IPC Server starting on '{}'...", pipe_name);
    println!("UI backend: {ui_backend}");

    let config_path = PathBuf::from("config/permissions.json");
    let audit_path = PathBuf::from("audit/audit.log");

    let allowlist = if config_path.exists() {
        AllowList::load_from_file(&config_path)?
    } else {
        AllowList::from_config(AllowListConfig::default())
    };

    let audit = Arc::new(AuditLoggerSync::new(&audit_path)?);

    // Create a channel bridging FsPermissionGate and the IPC consent forwarder
    let (consent_tx, consent_rx) = mpsc::channel(32);
    let consent_bridge = ChannelConsentBridge::with_secret_manager(
        consent_tx,
        vault(),
        std::time::Duration::from_secs(300),
    );

    let gate = FsPermissionGate::new(
        allowlist,
        Arc::clone(&audit),
        Arc::new(consent_bridge) as Arc<dyn fs_permission_gate::ConsentHandler>,
        vault(),
        Some(config_path),
    );

    // ── The connector ─────────────────────────────────────────────────────
    // Every enabled first-party server is mounted in this process and exposed
    // to the agent as one MCP endpoint, `server.tool`. The allowlist starts
    // read-only and grows as each module lands; anything absent is denied.
    #[cfg(unix)]
    let gateway = if ui_backend == "none" {
        eprintln!("[Harness] UI backend disabled; no MCP servers to mount.");
        None
    } else {
        let host = Arc::new(McpHost::new(Arc::new(AllowListPolicy::new([
            "ui.get_ui_tree",
            "ui.find_element",
            "ui.invalidate",
            "ui.doctor",
        ]))));
        host.mount_in_process(
            "ui",
            AutomatronMcp::new(HarnessClient::new(pipe_name.clone())),
        )
        .await?;
        let gateway = mcp_host::serve_gateway(Arc::clone(&host), &mcp_socket)?;
        eprintln!(
            "[Harness] MCP gateway on '{}' with servers: ui",
            gateway.path().display()
        );
        Some((host, gateway))
    };

    // Run the IPC server. It serves the Qt UI and the MCP server concurrently
    // and outlives both: clients disconnect, the daemon stays up.
    fs_permission_gate::ipc::run_ipc_server(&pipe_name, Arc::new(gate), consent_rx, ui_service)
        .await?;

    #[cfg(unix)]
    if let Some((host, gateway)) = gateway {
        gateway.shutdown().await;
        host.shutdown().await;
    }

    println!("[Harness] Shutdown complete.");
    Ok(())
}
