use fs_permission_gate::{
    AllowList, AllowListConfig, AuditLoggerSync, ChannelConsentBridge, PasswordVault,
    FsPermissionGate, SecretManager,
};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;

const OPERATOR_PASSWORD: &str = "secret123";

fn vault() -> Arc<dyn SecretManager> {
    Arc::new(PasswordVault::new(Some(OPERATOR_PASSWORD.to_string())).with_path_password("/vault", OPERATOR_PASSWORD))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().collect();

    #[cfg(windows)]
    let mut pipe_name = String::from(r"\\.\pipe\automatron-harness");
    #[cfg(not(windows))]
    let mut pipe_name = String::from("/tmp/automatron-harness.sock");

    let mut i = 1;
    while i < args.len() {
        if args[i] == "--pipe-name" && i + 1 < args.len() {
            pipe_name = args[i + 1].clone();
            i += 2;
        } else {
            i += 1;
        }
    }

    println!("=== Automatron Security & Execution Harness ===");
    println!("IPC Server starting on '{}'...", pipe_name);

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

    // Run the Named Pipe IPC server (blocks until client disconnects)
    fs_permission_gate::ipc::run_ipc_server(&pipe_name, Arc::new(gate), consent_rx).await?;

    println!("[Harness] Shutdown complete.");
    Ok(())
}
