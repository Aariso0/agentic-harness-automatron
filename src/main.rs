#[cfg(unix)]
use fs_command_exec::ExecutionEngine;
use fs_permission_gate::ipc::UiService;
use fs_permission_gate::{
    AllowList, AllowListConfig, AuditLoggerSync, ChannelConsentBridge, FsPermissionGate,
    PasswordVault, SecretManager,
};
#[cfg(unix)]
use fs_permission_gate::{FsExecMcp, FsGateAdapter};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;

use automatron_mcp::{AutomatronMcp, HarnessClient};
use mcp_host::{AllowListPolicy, McpHost};

fn load_and_scrub_operator_password() -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    let val = match std::env::var("AUTOMATRON_OPERATOR_PASSWORD") {
        Ok(val) if !val.trim().is_empty() => val,
        _ => {
            return Err(
                "AUTOMATRON_OPERATOR_PASSWORD environment variable must be set and non-empty"
                    .into(),
            )
        }
    };
    // Remove secret from process environment while single-threaded before Tokio starts.
    std::env::remove_var("AUTOMATRON_OPERATOR_PASSWORD");
    Ok(val)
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

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let operator_password = load_and_scrub_operator_password()?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async_main(operator_password))
}

async fn async_main(
    operator_password: String,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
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
    let mut workspace_root_arg: Option<PathBuf> = None;
    let mut no_fs = false;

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
            workspace_root_arg = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else if args[i] == "--no-fs" {
            no_fs = true;
            i += 1;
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
    let shell_enabled = allowlist.config().can_execute_shell;

    let audit = Arc::new(AuditLoggerSync::new(&audit_path)?);

    let (consent_tx, consent_rx) = mpsc::channel(32);
    let consent_bridge = ChannelConsentBridge::with_secret_manager(
        consent_tx,
        vault(&operator_password),
        std::time::Duration::from_secs(180),
    );

    let gate = Arc::new(FsPermissionGate::new(
        allowlist,
        Arc::clone(&audit),
        Arc::new(consent_bridge) as Arc<dyn fs_permission_gate::ConsentHandler>,
        vault(&operator_password),
        Some(config_path),
    ));

    #[cfg(not(unix))]
    let _ = (&workspace_root_arg, &no_fs, shell_enabled);

    #[cfg(unix)]
    let gateway = if no_fs && ui_backend == "none" {
        eprintln!("[Harness] Both UI backend and FS MCP are disabled; no MCP gateway started.");
        None
    } else {
        let mut allowed_tools = Vec::new();
        if ui_backend != "none" {
            allowed_tools.extend([
                "ui.get_ui_tree",
                "ui.find_element",
                "ui.invalidate",
                "ui.doctor",
            ]);
        }

        let exec_engine = if no_fs {
            None
        } else {
            let raw_root = match workspace_root_arg {
                Some(p) => p,
                None => std::env::current_dir()?,
            };
            let canonical_workspace = std::fs::canonicalize(&raw_root)?;
            println!("Workspace root: {}", canonical_workspace.display());

            let gate_adapter = Arc::new(FsGateAdapter::new(
                Arc::clone(&gate),
                &canonical_workspace,
                Some("agent-mcp".to_string()),
            ));
            let engine = Arc::new(ExecutionEngine::new(canonical_workspace, gate_adapter)?);
            allowed_tools.extend(["fs.read_file", "fs.write_file", "fs.list_directory"]);
            if shell_enabled {
                allowed_tools.push("fs.run_shell");
            }
            Some(engine)
        };

        let host = Arc::new(
            McpHost::new(Arc::new(AllowListPolicy::new(allowed_tools)))
                .with_deadline(std::time::Duration::from_secs(360)),
        );

        let mut mounted = Vec::new();
        if let Some(ref engine) = exec_engine {
            host.mount_in_process("fs", FsExecMcp::new(Arc::clone(engine)))
                .await?;
            mounted.push("fs");
        }
        if ui_backend != "none" {
            host.mount_in_process(
                "ui",
                AutomatronMcp::new(HarnessClient::new(pipe_name.clone())),
            )
            .await?;
            mounted.push("ui");
        }

        let gateway = mcp_host::serve_gateway(Arc::clone(&host), &mcp_socket)?;
        eprintln!(
            "[Harness] Mounted MCP servers: {} (shell enabled: {}) on '{}'",
            mounted.join(", "),
            shell_enabled,
            gateway.path().display()
        );
        Some((host, gateway, exec_engine))
    };

    fs_permission_gate::ipc::run_ipc_server(&pipe_name, gate, consent_rx, ui_service).await?;

    #[cfg(unix)]
    if let Some((host, gateway, exec_engine)) = gateway {
        if let Some(engine) = exec_engine {
            engine.shutdown();
        }
        gateway.shutdown().await;
        host.shutdown().await;
    }

    println!("[Harness] Shutdown complete.");
    Ok(())
}
