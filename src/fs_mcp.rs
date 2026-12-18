use fs_command_exec::{ExecError, ExecStatus, ExecutionEngine};
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_handler, tool_router, ServerHandler};
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ReadFileParams {
    /// Path relative to the workspace root.
    pub path: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct WriteFileParams {
    /// Path relative to the workspace root.
    pub path: String,
    /// UTF-8 file contents to write.
    pub content: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ListDirectoryParams {
    /// Directory path relative to the workspace root (defaults to ".").
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RunShellParams {
    /// Shell command to run with the workspace root as starting working directory.
    pub command: String,
}

/// In-process MCP server exposing `ExecutionEngine` tools (`read_file`, `write_file`,
/// `list_directory`, `run_shell`) gated by `FsPermissionGate`.
#[derive(Clone)]
pub struct FsExecMcp {
    engine: Arc<ExecutionEngine>,
    tool_router: ToolRouter<Self>,
}

impl FsExecMcp {
    pub fn new(engine: Arc<ExecutionEngine>) -> Self {
        Self {
            engine,
            tool_router: Self::tool_router(),
        }
    }
}

#[tool_router]
impl FsExecMcp {
    #[tool(
        name = "read_file",
        description = "Read a file inside the workspace (capped at 5 MiB). Enforces open-handle path confinement and FsPermissionGate authorization."
    )]
    async fn read_file(&self, Parameters(params): Parameters<ReadFileParams>) -> CallToolResult {
        match self.engine.read_file(&params.path).await {
            Ok(res) => match String::from_utf8(res.content) {
                Ok(text) => CallToolResult::structured(json!({
                    "path": params.path,
                    "encoding": "utf-8",
                    "content": text,
                    "truncated": res.truncated,
                    "byte_count": res.byte_count,
                })),
                Err(err) => {
                    let bytes = err.into_bytes();
                    CallToolResult::structured(json!({
                        "path": params.path,
                        "encoding": "lossy-utf8",
                        "content": String::from_utf8_lossy(&bytes),
                        "truncated": res.truncated,
                        "byte_count": res.byte_count,
                    }))
                }
            },
            Err(err) => exec_error_result(&err),
        }
    }

    #[tool(
        name = "write_file",
        description = "Write UTF-8 text to a file inside the workspace. Enforces path confinement, configured max_write_size, CreateDir permission for missing parents, and FsPermissionGate authorization."
    )]
    async fn write_file(&self, Parameters(params): Parameters<WriteFileParams>) -> CallToolResult {
        let byte_len = params.content.len();
        match self
            .engine
            .write_file(&params.path, params.content.as_bytes())
            .await
        {
            Ok(()) => CallToolResult::structured(json!({
                "ok": true,
                "path": params.path,
                "bytes_written": byte_len,
            })),
            Err(err) => exec_error_result(&err),
        }
    }

    #[tool(
        name = "list_directory",
        description = "List sorted entries inside a workspace directory. Enforces path confinement and FsPermissionGate authorization."
    )]
    async fn list_directory(
        &self,
        Parameters(params): Parameters<ListDirectoryParams>,
    ) -> CallToolResult {
        let target = params.path.as_deref().unwrap_or(".");
        match self.engine.list_directory(target).await {
            Ok(entries) => CallToolResult::structured(json!({
                "path": target,
                "entries": entries,
            })),
            Err(err) => exec_error_result(&err),
        }
    }

    #[tool(
        name = "run_shell",
        description = "Run a shell command in workspace_root after command validation and FsPermissionGate consent (disabled by default; executes with host OS access unless externally sandboxed)."
    )]
    async fn run_shell(&self, Parameters(params): Parameters<RunShellParams>) -> CallToolResult {
        match self.engine.run_shell(&params.command).await {
            Ok(res) => {
                let status = match res.status() {
                    ExecStatus::Completed => "completed",
                    ExecStatus::TimedOut => "timed_out",
                    ExecStatus::Killed { .. } => "killed",
                };
                let signal = match res.status() {
                    ExecStatus::Killed { signal } => Some(signal.as_str()),
                    _ => None,
                };
                CallToolResult::structured(json!({
                    "status": status,
                    "signal": signal,
                    "exit_code": res.exit_code(),
                    "stdout": res.stdout(),
                    "stderr": res.stderr(),
                    "duration_ms": res.duration_ms(),
                    "truncated": res.truncated(),
                    "spill_path": res.spill_path(),
                    "capture_warning": res.capture_warning(),
                }))
            }
            Err(err) => exec_error_result(&err),
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for FsExecMcp {}

fn exec_error_result(err: &ExecError) -> CallToolResult {
    let (code, retryable, request_id) = match err {
        ExecError::Denied { .. } => ("PermissionDenied", false, None),
        ExecError::PendingConsent { request_id } => {
            ("PendingConsent", true, Some(request_id.as_str()))
        }
        ExecError::PolicyBlocked { .. } => ("PolicyBlocked", false, None),
        ExecError::SpawnFailed { .. } => ("SpawnFailed", false, None),
        ExecError::Io { .. } => ("IoError", false, None),
        ExecError::Internal { .. } => ("Internal", false, None),
    };

    CallToolResult::structured_error(json!({
        "code": code,
        "message": err.to_string(),
        "retryable": retryable,
        "request_id": request_id,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs_permissions::{
        AllowList, AllowListConfig, AuditLoggerSync, AutomatedConsentHandler, FsGateAdapter,
        FsPermissionGate, PasswordVault,
    };
    use mcp_host::{AllowListPolicy, McpHost};
    use rmcp::model::CallToolRequestParams;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fs_mcp_test_{}_{}_{}",
            name,
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::canonicalize(&dir).expect("canonicalize temp dir")
    }

    #[tokio::test]
    async fn mcp_host_routes_fs_tools_through_gate_and_engine() {
        let ws = temp_dir("ws");
        let log_dir = temp_dir("audit");
        let ws_glob = format!("{}/**", ws.to_string_lossy().replace('\\', "/"));

        let allowlist = AllowList::from_config(AllowListConfig {
            read_paths: vec![ws_glob.clone()],
            write_paths: vec![ws_glob],
            denied_paths: vec![],
            high_risk_paths: vec![],
            max_write_size: Some(16),
            can_execute_shell: true,
            ..Default::default()
        });
        let audit = Arc::new(AuditLoggerSync::new(log_dir.join("audit.log")).expect("audit"));
        let handler = Arc::new(AutomatedConsentHandler::new(false, None));
        let vault = Arc::new(PasswordVault::new(None));
        let gate = Arc::new(FsPermissionGate::new(
            allowlist, audit, handler, vault, None,
        ));

        let adapter = Arc::new(FsGateAdapter::new(
            Arc::clone(&gate),
            &ws,
            Some("agent-mcp".into()),
        ));
        let engine = Arc::new(ExecutionEngine::new(ws.clone(), adapter).expect("init engine"));

        let host = McpHost::new(Arc::new(AllowListPolicy::new([
            "fs.read_file",
            "fs.write_file",
            "fs.list_directory",
            "fs.run_shell",
        ])));
        host.mount_in_process("fs", FsExecMcp::new(engine))
            .await
            .expect("mount fs mcp");

        let mut write_req = CallToolRequestParams::new("fs.write_file");
        write_req.arguments = json!({ "path": "hello.txt", "content": "from mcp" })
            .as_object()
            .cloned();
        let write_res = host.call(write_req, None).await;
        assert_ne!(write_res.is_error, Some(true));

        let mut oversize_req = CallToolRequestParams::new("fs.write_file");
        oversize_req.arguments = json!({ "path": "big.txt", "content": "01234567890123456" })
            .as_object()
            .cloned();
        let oversize_res = host.call(oversize_req, None).await;
        assert_eq!(oversize_res.is_error, Some(true));
        let oversize_body = oversize_res.structured_content.expect("error body");
        assert_eq!(oversize_body["code"], "PolicyBlocked");

        let mut read_req = CallToolRequestParams::new("fs.read_file");
        read_req.arguments = json!({ "path": "hello.txt" }).as_object().cloned();
        let read_res = host.call(read_req, None).await;
        assert_ne!(read_res.is_error, Some(true));
        let body = read_res.structured_content.expect("structured body");
        assert_eq!(body["content"], "from mcp");

        let mut blocked_req = CallToolRequestParams::new("fs.run_shell");
        blocked_req.arguments = json!({ "command": "rm -fr ." }).as_object().cloned();
        let blocked_res = host.call(blocked_req, None).await;
        assert_eq!(blocked_res.is_error, Some(true));
        let err_body = blocked_res.structured_content.expect("error body");
        assert_eq!(err_body["code"], "PolicyBlocked");

        host.shutdown().await;
        let _ = std::fs::remove_dir_all(&ws);
        let _ = std::fs::remove_dir_all(&log_dir);
    }
}
