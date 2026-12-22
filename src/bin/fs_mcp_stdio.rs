//! Standalone stdio MCP entrypoint exposing `FsExecMcp` (`read_file`,
//! `write_file`, `list_directory`, `run_shell`) for any standard MCP harness.
//!
//! stdout is reserved exclusively for JSON-RPC. All diagnostics go to stderr.

use fs_command_exec::ExecutionEngine;
use fs_permission_gate::{
    AllowList, AllowListConfig, AuditLoggerSync, AutomatedConsentHandler, FsExecMcp, FsGateAdapter,
    FsPermissionGate, PasswordVault,
};
use rmcp::ServiceExt;
use std::path::PathBuf;
use std::sync::Arc;

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Scrub daemon secret if inherited before starting Tokio worker threads.
    let operator_password = std::env::var("AUTOMATRON_OPERATOR_PASSWORD")
        .ok()
        .filter(|v| !v.trim().is_empty());
    std::env::remove_var("AUTOMATRON_OPERATOR_PASSWORD");

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async_main(operator_password))
}

async fn async_main(
    operator_password: Option<String>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().collect();
    let mut workspace_arg: Option<PathBuf> =
        std::env::var_os("AUTOMATRON_WORKSPACE").map(PathBuf::from);
    let mut config_arg: Option<PathBuf> = None;
    let mut audit_arg: Option<PathBuf> = None;

    let mut i = 1;
    while i < args.len() {
        if args[i] == "--workspace" && i + 1 < args.len() {
            workspace_arg = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else if args[i] == "--config" && i + 1 < args.len() {
            config_arg = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else if args[i] == "--audit" && i + 1 < args.len() {
            audit_arg = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else {
            i += 1;
        }
    }

    let raw_ws = match workspace_arg {
        Some(p) => p,
        None => std::env::current_dir()?,
    };
    let canonical_ws = std::fs::canonicalize(&raw_ws)?;

    let allowlist = match config_arg {
        Some(ref path) => AllowList::load_from_file(path)?,
        None => {
            let ws_exact = canonical_ws
                .to_string_lossy()
                .replace('\\', "/")
                .trim_end_matches('/')
                .to_string();
            let ws_glob = format!("{}/**", ws_exact);
            AllowList::from_config(AllowListConfig {
                read_paths: vec![ws_exact, ws_glob.clone()],
                write_paths: vec![ws_glob],
                ..AllowListConfig::default()
            })
        }
    };

    let audit_path = audit_arg.unwrap_or_else(|| {
        std::env::temp_dir()
            .join("automatron-fs-mcp")
            .join("audit.log")
    });
    let audit = Arc::new(AuditLoggerSync::new(&audit_path)?);

    // Fail-closed consent handler for standalone stdio mode (no Qt IPC UI attached).
    let handler = Arc::new(AutomatedConsentHandler::new(false, None));
    let vault = Arc::new(PasswordVault::new(operator_password));
    let gate = Arc::new(FsPermissionGate::new(
        allowlist, audit, handler, vault, None,
    ));

    let adapter = Arc::new(FsGateAdapter::new(
        Arc::clone(&gate),
        &canonical_ws,
        Some("agent-mcp-stdio".to_string()),
    ));
    let engine = Arc::new(ExecutionEngine::new(canonical_ws.clone(), adapter)?);

    eprintln!(
        "[fs-mcp-stdio] ready (workspace: {}, audit: {})",
        canonical_ws.display(),
        audit_path.display()
    );

    let service = FsExecMcp::new(Arc::clone(&engine));
    let transport = rmcp::transport::stdio();
    service.serve(transport).await?.waiting().await?;

    engine.shutdown();
    eprintln!("[fs-mcp-stdio] stopped");
    Ok(())
}
