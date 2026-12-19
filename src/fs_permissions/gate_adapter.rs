use super::{FsPermissionGate, PathOperation, PermissionDecision};
use fs_command_exec::{ExecError, PolicyGate};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

/// Connects `fs_command_exec::ExecutionEngine` to `FsPermissionGate` asynchronously.
pub struct FsGateAdapter {
    gate: Arc<FsPermissionGate>,
    workspace_root: PathBuf,
    agent_id: Option<String>,
}

impl FsGateAdapter {
    pub fn new(
        gate: Arc<FsPermissionGate>,
        workspace_root: impl Into<PathBuf>,
        agent_id: Option<String>,
    ) -> Self {
        let root = workspace_root.into();
        let canonical = std::fs::canonicalize(&root).unwrap_or(root);
        Self {
            gate,
            workspace_root: canonical,
            agent_id,
        }
    }
}

impl PolicyGate for FsGateAdapter {
    fn check_shell<'a>(
        &'a self,
        command: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<(), ExecError>> + Send + 'a>> {
        Box::pin(async move {
            let decision = self
                .gate
                .check_shell_permission(self.agent_id.as_deref(), command)
                .await;
            map_decision(decision)
        })
    }

    fn check_fs<'a>(
        &'a self,
        path: &'a str,
        is_write: bool,
    ) -> Pin<Box<dyn Future<Output = Result<(), ExecError>> + Send + 'a>> {
        Box::pin(async move {
            // Attach workspace_root so AllowList never resolves new files against current_dir().
            let full_path = if path == "." || path.is_empty() {
                self.workspace_root.clone()
            } else {
                self.workspace_root.join(path)
            };

            let op = if is_write {
                PathOperation::Write
            } else {
                PathOperation::Read
            };

            let decision = self
                .gate
                .check_permission(self.agent_id.as_deref(), &full_path, op)
                .await;
            map_decision(decision)
        })
    }

    fn check_write<'a>(
        &'a self,
        path: &'a str,
        byte_len: usize,
        missing_parents: &'a [String],
    ) -> Pin<Box<dyn Future<Output = Result<(), ExecError>> + Send + 'a>> {
        Box::pin(async move {
            let allowlist = self.gate.allowlist();
            let max_write_size = {
                let reader = allowlist.read().await;
                reader.config().max_write_size
            };
            if let Some(limit) = max_write_size {
                if (byte_len as u64) > limit {
                    return Err(ExecError::PolicyBlocked {
                        rule: format!(
                            "Write size {} bytes exceeds configured maximum {} bytes.",
                            byte_len, limit
                        ),
                    });
                }
            }

            // Enforce CreateDir on every missing parent before checking Write on the leaf.
            for parent_rel in missing_parents {
                let parent_full = self.workspace_root.join(parent_rel);
                let dir_decision = self
                    .gate
                    .check_permission(
                        self.agent_id.as_deref(),
                        &parent_full,
                        PathOperation::CreateDir,
                    )
                    .await;
                map_decision(dir_decision)?;
            }

            let full_path = if path == "." || path.is_empty() {
                self.workspace_root.clone()
            } else {
                self.workspace_root.join(path)
            };

            let decision = self
                .gate
                .check_permission(self.agent_id.as_deref(), &full_path, PathOperation::Write)
                .await;
            map_decision(decision)
        })
    }
}

fn map_decision(decision: PermissionDecision) -> Result<(), ExecError> {
    match decision {
        PermissionDecision::Granted => Ok(()),
        PermissionDecision::Denied { reason } => Err(ExecError::Denied { reason }),
        PermissionDecision::PendingConsent { request_id } => {
            Err(ExecError::PendingConsent { request_id })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs_permissions::{
        AllowList, AllowListConfig, AuditLoggerSync, AutomatedConsentHandler, PasswordVault,
    };
    use fs_command_exec::ExecutionEngine;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fs_gate_adapter_test_{}_{}_{}",
            name,
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::canonicalize(&dir).expect("canonicalize temp dir")
    }

    #[tokio::test]
    async fn execution_engine_respects_fs_permission_gate() {
        let ws = temp_dir("ws");
        let log_dir = temp_dir("audit");
        let ws_glob = format!("{}/**", ws.to_string_lossy().replace('\\', "/"));

        let allowlist = AllowList::from_config(AllowListConfig {
            read_paths: vec![ws_glob.clone()],
            write_paths: vec![ws_glob],
            denied_paths: vec![],
            high_risk_paths: vec![],
            can_execute_shell: true,
            ..Default::default()
        });
        let audit = Arc::new(AuditLoggerSync::new(log_dir.join("audit.log")).expect("audit"));
        let handler = Arc::new(AutomatedConsentHandler::new(false, None));
        let vault = Arc::new(PasswordVault::new(None));
        let gate = Arc::new(FsPermissionGate::new(
            allowlist,
            audit,
            handler.clone(),
            vault,
            None,
        ));

        let adapter = Arc::new(FsGateAdapter::new(
            Arc::clone(&gate),
            &ws,
            Some("test-agent".into()),
        ));
        let engine = ExecutionEngine::new(ws.clone(), adapter).expect("init engine");

        engine
            .write_file("notes/hello.txt", b"world")
            .await
            .expect("allowed write");
        let read = engine
            .read_file("notes/hello.txt")
            .await
            .expect("allowed read");
        assert_eq!(read.content, b"world");

        let err = engine
            .read_file(".env")
            .await
            .expect_err("floor must deny .env");
        assert!(matches!(err, ExecError::Denied { .. }));
        assert!(handler.get_last_request().await.is_none());

        let err = engine
            .run_shell("rm -fr notes")
            .await
            .expect_err("validator must block rm -fr");
        assert!(matches!(err, ExecError::PolicyBlocked { .. }));
        assert!(handler.get_last_request().await.is_none());

        let err = engine
            .run_shell("echo hi")
            .await
            .expect_err("unapproved shell must prompt and deny");
        assert!(matches!(err, ExecError::Denied { .. }));
        let last_req = handler
            .get_last_request()
            .await
            .expect("consent prompt recorded");
        assert_eq!(last_req.operation, PathOperation::Execute);

        let _ = std::fs::remove_dir_all(&ws);
        let _ = std::fs::remove_dir_all(&log_dir);
    }

    #[tokio::test]
    async fn disabled_create_dirs_blocks_missing_parents_and_enforces_max_write_size() {
        let ws = temp_dir("limits");
        let log_dir = temp_dir("audit-limits");
        let ws_glob = format!("{}/**", ws.to_string_lossy().replace('\\', "/"));

        let allowlist = AllowList::from_config(AllowListConfig {
            read_paths: vec![ws_glob.clone()],
            write_paths: vec![ws_glob],
            denied_paths: vec![],
            high_risk_paths: vec![],
            can_create_dirs: false,
            max_write_size: Some(8),
            ..Default::default()
        });
        let audit = Arc::new(AuditLoggerSync::new(log_dir.join("audit.log")).expect("audit"));
        let handler = Arc::new(AutomatedConsentHandler::new(true, None));
        let vault = Arc::new(PasswordVault::new(None));
        let gate = Arc::new(FsPermissionGate::new(
            allowlist, audit, handler, vault, None,
        ));

        let adapter = Arc::new(FsGateAdapter::new(
            Arc::clone(&gate),
            &ws,
            Some("test-agent".into()),
        ));
        let engine = ExecutionEngine::new(ws.clone(), adapter).expect("init engine");

        engine
            .write_file("direct.txt", b"ok")
            .await
            .expect("existing parent write succeeds");

        let err = engine
            .write_file("new_parent/sub/file.txt", b"ok")
            .await
            .expect_err("missing parent must fail when can_create_dirs=false");
        assert!(matches!(err, ExecError::Denied { .. }));
        assert!(!ws.join("new_parent").exists());

        let err = engine
            .write_file("oversize.txt", b"0123456789")
            .await
            .expect_err("write exceeding max_write_size must fail");
        assert!(matches!(err, ExecError::PolicyBlocked { .. }));

        let _ = std::fs::remove_dir_all(&ws);
        let _ = std::fs::remove_dir_all(&log_dir);
    }
}
