use fs_command_exec::ExecutionEngine;
use fs_permission_gate::ipc::UiService;
#[cfg(unix)]
use fs_permission_gate::FsExecMcp;
use fs_permission_gate::{
    AllowList, AllowListConfig, AuditLoggerSync, ChannelConsentBridge, FsGateAdapter,
    FsPermissionGate, PasswordVault, SecretManager,
};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;

use automatron_mcp::{AutomatronMcp, HarnessClient};
use mcp_host::{AllowListPolicy, McpHost};

fn load_operator_password() -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    match std::env::var("AUTOMATRON_OPERATOR_PASSWORD") {
        Ok(val) if !val.trim().is_empty() => Ok(val),
        _ => Err(
            "AUTOMATRON_OPERATOR_PASSWORD environment variable must be set and non-empty".into(),
        ),
    }
}

fn default_mcp_socket() -> PathBuf {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    runtime.join("automatron").join("mcp.sock")
}

fn vault(password: &str) -> Arc<dyn SecretManager> {
    Arc::new(PasswordVault::new(Some(password.to_string())).with_path_password("/vault", password))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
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
    let mut workspace_root = std::env::current_dir()?;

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
        } else if args[i] == "--workspace" && i + 1 < args.len() {
            workspace_root = PathBuf::from(&args[i + 1]);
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
    println!("Workspace root: {}", workspace_root.display());

    let config_path = PathBuf::from("config/permissions.json");
    let audit_path = PathBuf::from("audit/audit.log");

    let allowlist = if config_path.exists() {
        AllowList::load_from_file(&config_path)?
    } else {
        AllowList::from_config(AllowListConfig::default())
    };

    let audit = Arc::new(AuditLoggerSync::new(&audit_path)?);
    let operator_password = load_operator_password()?;

    let (consent_tx, consent_rx) = mpsc::channel(32);
    let consent_bridge = ChannelConsentBridge::with_secret_manager(
        consent_tx,
        vault(&operator_password),
        std::time::Duration::from_secs(300),
    );

    let gate = Arc::new(FsPermissionGate::new(
        allowlist,
        Arc::clone(&audit),
        Arc::new(consent_bridge) as Arc<dyn fs_permission_gate::ConsentHandler>,
        vault(&operator_password),
        Some(config_path),
    ));

    let gate_adapter = Arc::new(FsGateAdapter::new(
        Arc::clone(&gate),
        &workspace_root,
        Some("agent-mcp".to_string()),
    ));
    let exec_engine = Arc::new(ExecutionEngine::new(workspace_root, gate_adapter)?);

    #[cfg(not(unix))]
    let _ = &exec_engine;

    #[cfg(unix)]
    let gateway = {
        let host = Arc::new(
            McpHost::new(Arc::new(AllowListPolicy::new([
                "ui.get_ui_tree",
                "ui.find_element",
                "ui.invalidate",
                "ui.doctor",
                "fs.read_file",
                "fs.write_file",
                "fs.list_directory",
                "fs.run_shell",
            ])))
            .with_deadline(std::time::Duration::from_secs(360)),
        );

        host.mount_in_process("fs", FsExecMcp::new(Arc::clone(&exec_engine)))
            .await?;

        if ui_backend == "none" {
            eprintln!("[Harness] UI backend disabled; mounted MCP servers: fs");
        } else {
            host.mount_in_process(
                "ui",
                AutomatronMcp::new(HarnessClient::new(pipe_name.clone())),
            )
            .await?;
            eprintln!("[Harness] Mounted MCP servers: fs, ui");
        }

        let gateway = mcp_host::serve_gateway(Arc::clone(&host), &mcp_socket)?;
        eprintln!("[Harness] MCP gateway on '{}'", gateway.path().display());
        Some((host, gateway))
    };

    fs_permission_gate::ipc::run_ipc_server(&pipe_name, gate, consent_rx, ui_service).await?;

    #[cfg(unix)]
    if let Some((host, gateway)) = gateway {
        gateway.shutdown().await;
        host.shutdown().await;
    }

    println!("[Harness] Shutdown complete.");
    Ok(())
}
