use fs_permission_gate::ipc::UiService;
use fs_permission_gate::lifecycle::SessionLifecycle;
use fs_permission_gate::{
    AllowList, AllowListConfig, AuditLoggerSync, ChannelConsentBridge, FsPermissionGate,
    PasswordVault, SecretManager,
};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;

const OPERATOR_PASSWORD: &str = "secret123";

fn vault() -> Arc<dyn SecretManager> {
    Arc::new(
        PasswordVault::new(Some(OPERATOR_PASSWORD.to_string()))
            .with_path_password("/vault", OPERATOR_PASSWORD),
    )
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().collect();

    #[cfg(windows)]
    let mut pipe_name = String::from(r"\\.\pipe\automatron-harness");
    #[cfg(not(windows))]
    let mut pipe_name = String::from("/tmp/automatron-harness.sock");

    // `fixture` is the default until a real platform backend implements
    // `UiBackend`; `none` disables UI introspection without disabling the
    // daemon. See `modules/ui-introspection.md`.
    let mut ui_backend = String::from("fixture");

    let mut i = 1;
    while i < args.len() {
        if args[i] == "--pipe-name" && i + 1 < args.len() {
            pipe_name = args[i + 1].clone();
            i += 2;
        } else if args[i] == "--ui-backend" && i + 1 < args.len() {
            ui_backend = args[i + 1].clone();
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

    let scope = allowlist
        .config()
        .read_paths
        .iter()
        .chain(allowlist.config().write_paths.iter())
        .cloned()
        .collect::<Vec<_>>();

    let gate = FsPermissionGate::new(
        allowlist,
        Arc::clone(&audit),
        Arc::new(consent_bridge) as Arc<dyn fs_permission_gate::ConsentHandler>,
        vault(),
        Some(config_path),
    );

    // Run the IPC server. It serves the Qt UI and the MCP server concurrently
    // and outlives both: clients disconnect, the daemon stays up.
    let lifecycle = SessionLifecycle::start_session(scope);
    fs_permission_gate::ipc::run_ipc_server_with_lifecycle(
        &pipe_name,
        Arc::new(gate),
        consent_rx,
        ui_service,
        lifecycle,
    )
    .await?;

    println!("[Harness] Shutdown complete.");
    Ok(())
}
