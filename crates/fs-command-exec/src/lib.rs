//! Workspace filesystem and shell execution coordinator.
//!
//! Binds file operations to a single canonicalized, verified `cap_std::fs::Dir`
//! handle opened at construction time, enforces preflight validation before
//! calling `PolicyGate`, and routes shell execution with process-group cleanup
//! and bounded workspace spill capture.

mod fs;
mod output;
mod shell;
pub mod validator;

use cap_std::ambient_authority;
use cap_std::fs::Dir;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use thiserror::Error;
use tokio::sync::watch;

/// A unified result type for all execution operations.
pub type ExecOutcome<T> = Result<T, ExecError>;

/// Explicit error shapes ensuring security blocks are never confused with command or I/O failures.
#[derive(Debug, Error)]
pub enum ExecError {
    #[error("Execution denied by permission gate: {reason}")]
    Denied { reason: String },

    #[error("Consent required to proceed. Request ID: {request_id}")]
    PendingConsent { request_id: String },

    #[error("Policy blocked execution: {rule}")]
    PolicyBlocked { rule: String },

    #[error("Failed to spawn program '{program}': {message}")]
    SpawnFailed { program: String, message: String },

    #[error("IO error at '{path}': {message}")]
    Io { path: String, message: String },

    #[error("Internal execution error: {message}")]
    Internal { message: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecStatus {
    Completed,
    TimedOut,
    Killed { signal: String },
}

/// Structured result for shell command executions.
#[derive(Debug, Clone)]
pub struct ExecutionResult {
    status: ExecStatus,
    stdout: String,
    stderr: String,
    exit_code: Option<i32>,
    duration_ms: u64,
    truncated: bool,
    spill_path: Option<String>,
    capture_warning: Option<String>,
}

impl ExecutionResult {
    /// Safely constructs the result and enforces the `spill_path` invariant.
    pub fn new(
        status: ExecStatus,
        stdout: String,
        stderr: String,
        exit_code: Option<i32>,
        duration_ms: u64,
        truncated: bool,
        spill_path: Option<String>,
    ) -> Result<Self, &'static str> {
        if truncated && spill_path.is_none() {
            return Err("Invariant violated: truncated is true but spill_path is None");
        }
        if !truncated && spill_path.is_some() {
            return Err("Invariant violated: spill_path provided but truncated is false");
        }

        Ok(Self {
            status,
            stdout,
            stderr,
            exit_code,
            duration_ms,
            truncated,
            spill_path,
            capture_warning: None,
        })
    }

    pub fn with_capture_warning(mut self, warning: impl Into<String>) -> Self {
        self.capture_warning = Some(warning.into());
        self
    }

    pub fn status(&self) -> &ExecStatus {
        &self.status
    }

    pub fn stdout(&self) -> &str {
        &self.stdout
    }

    pub fn stderr(&self) -> &str {
        &self.stderr
    }

    pub fn exit_code(&self) -> Option<i32> {
        self.exit_code
    }

    pub fn duration_ms(&self) -> u64 {
        self.duration_ms
    }

    pub fn truncated(&self) -> bool {
        self.truncated
    }

    pub fn spill_path(&self) -> Option<&str> {
        self.spill_path.as_deref()
    }

    pub fn capture_warning(&self) -> Option<&str> {
        self.capture_warning.as_deref()
    }
}

/// Structured result for file reads (supports binary safely).
#[derive(Debug, Clone)]
pub struct FileReadResult {
    pub content: Vec<u8>,
    pub truncated: bool,
    pub byte_count: usize,
}

/// Dependency Inversion: allows `ExecutionEngine` to await `FsPermissionGate`
/// in the root crate without introducing a circular dependency.
pub trait PolicyGate: Send + Sync {
    fn check_shell<'a>(
        &'a self,
        command: &'a str,
    ) -> Pin<Box<dyn Future<Output = Result<(), ExecError>> + Send + 'a>>;

    fn check_fs<'a>(
        &'a self,
        path: &'a str,
        is_write: bool,
    ) -> Pin<Box<dyn Future<Output = Result<(), ExecError>> + Send + 'a>>;

    /// Authorizes a file write with its payload length and any missing parent
    /// directories that would need creation. Defaults to `check_fs(path, true)`.
    fn check_write<'a>(
        &'a self,
        path: &'a str,
        _byte_len: usize,
        _missing_parents: &'a [String],
    ) -> Pin<Box<dyn Future<Output = Result<(), ExecError>> + Send + 'a>> {
        self.check_fs(path, true)
    }
}

/// Primary coordinator holding a verified open workspace directory handle and policy gate.

pub struct ExecutionEngine {
    workspace_root: PathBuf,
    workspace_dir: Arc<Dir>,
    gate: Arc<dyn PolicyGate>,
    shutdown_tx: watch::Sender<bool>,
    _shutdown_rx: watch::Receiver<bool>,
}

impl ExecutionEngine {
    /// Creates an `ExecutionEngine` after canonicalizing, verifying, and opening
    /// `workspace_root` once so subsequent operations never reopen the root by pathname.
    pub fn new(workspace_root: PathBuf, gate: Arc<dyn PolicyGate>) -> ExecOutcome<Self> {
        let canonical_root = std::fs::canonicalize(&workspace_root).map_err(|e| ExecError::Io {
            path: workspace_root.to_string_lossy().to_string(),
            message: format!("Failed to canonicalize workspace root: {}", e),
        })?;

        let meta = std::fs::symlink_metadata(&canonical_root).map_err(|e| ExecError::Io {
            path: canonical_root.to_string_lossy().to_string(),
            message: e.to_string(),
        })?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(ExecError::Io {
                path: canonical_root.to_string_lossy().to_string(),
                message: "Workspace root must be a real directory".to_string(),
            });
        }

        let dir = Dir::open_ambient_dir(&canonical_root, ambient_authority()).map_err(|e| {
            ExecError::Io {
                path: canonical_root.to_string_lossy().to_string(),
                message: format!("Failed to open workspace root: {}", e),
            }
        })?;

        let opened_meta = dir.dir_metadata().map_err(|e| ExecError::Io {
            path: canonical_root.to_string_lossy().to_string(),
            message: format!("Failed to inspect opened workspace root: {}", e),
        })?;
        if !fs::same_std_and_cap_dir_identity(&meta, &opened_meta) {
            return Err(ExecError::Io {
                path: canonical_root.to_string_lossy().to_string(),
                message: "Workspace root identity changed while opening".to_string(),
            });
        }

        let (shutdown_tx, shutdown_rx) = watch::channel(false);

        Ok(Self {
            workspace_root: canonical_root,
            workspace_dir: Arc::new(dir),
            gate,
            shutdown_tx,
            _shutdown_rx: shutdown_rx,
        })
    }

    pub fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }

    /// Signals all in-flight and future operations to abort and terminate child process groups.

    pub fn shutdown(&self) {
        let _ = self.shutdown_tx.send_replace(true);
    }

    fn ensure_active(&self) -> ExecOutcome<()> {
        if *self.shutdown_tx.borrow() {
            return Err(ExecError::Denied {
                reason: "Execution engine is shutting down".to_string(),
            });
        }
        Ok(())
    }

    /// Executes a shell command after fail-fast validation, `PolicyGate` authorization,
    /// and a post-consent shutdown barrier check.
    ///
    /// Note: Admitted commands execute with `workspace_root` as their working directory
    /// under the host OS permissions of the daemon process; this method does not impose
    /// an OS filesystem sandbox or route child syscalls back through `FsPermissionGate`.
    pub async fn run_shell(&self, command: &str) -> ExecOutcome<ExecutionResult> {
        self.ensure_active()?;

        // 1. Fail fast on disallowed or oversized commands before prompting/granting via PolicyGate.
        validator::validate_command(command)?;

        // 2. Ask the PolicyGate at the exact moment of execution.
        self.gate.check_shell(command).await?;

        // 3. Re-check admission barrier after potentially blocking in operator consent.
        self.ensure_active()?;

        // 4. Execute with process-group cleanup and bounded spill capture.
        shell::execute_command(
            &self.workspace_root,
            Arc::clone(&self.workspace_dir),
            command,
            Arc::clone(&self.gate),
            self.shutdown_tx.subscribe(),
        )
        .await
    }

    /// Safely reads up to `MAX_READ_BYTES` from a workspace-confined file.
    pub async fn read_file(&self, target_path: &str) -> ExecOutcome<FileReadResult> {
        self.ensure_active()?;
        let rel = fs::normalize_relative_path(target_path)?;
        if rel.as_os_str().is_empty() {
            return Err(ExecError::PolicyBlocked {
                rule: "Target path must name a file, not the workspace root.".to_string(),
            });
        }
        let gate_path = rel.to_string_lossy().into_owned();
        self.gate.check_fs(&gate_path, false).await?;
        self.ensure_active()?;
        fs::read_file(Arc::clone(&self.workspace_dir), &rel).await
    }

    /// Safely writes bytes to a workspace-confined file, enforcing `CreateDir` permission
    /// when missing parent directories must be created.
    pub async fn write_file(&self, target_path: &str, data: &[u8]) -> ExecOutcome<()> {
        self.ensure_active()?;
        let rel = fs::normalize_relative_path(target_path)?;
        if rel.as_os_str().is_empty() {
            return Err(ExecError::PolicyBlocked {
                rule: "Target path must name a file, not the workspace root.".to_string(),
            });
        }

        let missing_parents =
            fs::missing_parent_dirs(Arc::clone(&self.workspace_dir), &rel).await?;
        let allow_create_parents = !missing_parents.is_empty();

        let gate_path = rel.to_string_lossy().into_owned();
        self.gate
            .check_write(&gate_path, data.len(), &missing_parents)
            .await?;
        self.ensure_active()?;

        fs::write_file(
            Arc::clone(&self.workspace_dir),
            &rel,
            data,
            allow_create_parents,
        )
        .await
    }

    /// Safely lists sorted UTF-8 entries inside a workspace-confined directory.
    pub async fn list_directory(&self, target_path: &str) -> ExecOutcome<Vec<String>> {
        self.ensure_active()?;
        let rel = fs::normalize_relative_path(target_path)?;
        let gate_path = if rel.as_os_str().is_empty() {
            ".".to_string()
        } else {
            rel.to_string_lossy().into_owned()
        };
        self.gate.check_fs(&gate_path, false).await?;
        self.ensure_active()?;
        fs::list_directory(Arc::clone(&self.workspace_dir), &rel).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    struct RecordingGate {
        calls: AtomicUsize,
        last_fs_path: Mutex<Option<String>>,
    }

    impl RecordingGate {
        fn new() -> Self {
            Self {
                calls: AtomicUsize::new(0),
                last_fs_path: Mutex::new(None),
            }
        }
    }

    impl PolicyGate for RecordingGate {
        fn check_shell<'a>(
            &'a self,
            _command: &'a str,
        ) -> Pin<Box<dyn Future<Output = Result<(), ExecError>> + Send + 'a>> {
            Box::pin(async move {
                self.calls.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
        }

        fn check_fs<'a>(
            &'a self,
            path: &'a str,
            _is_write: bool,
        ) -> Pin<Box<dyn Future<Output = Result<(), ExecError>> + Send + 'a>> {
            Box::pin(async move {
                self.calls.fetch_add(1, Ordering::SeqCst);
                *self.last_fs_path.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(path.to_string());
                Ok(())
            })
        }
    }

    #[test]
    fn execution_result_enforces_spill_invariant() {
        assert!(ExecutionResult::new(
            ExecStatus::Completed,
            "out".into(),
            String::new(),
            Some(0),
            1,
            true,
            None,
        )
        .is_err());

        assert!(ExecutionResult::new(
            ExecStatus::Completed,
            "out".into(),
            String::new(),
            Some(0),
            1,
            false,
            Some("spill.log".into()),
        )
        .is_err());
    }

    #[tokio::test]
    async fn run_shell_blocks_destructive_before_calling_gate() {
        let ws = std::env::temp_dir().join(format!("exec-engine-test-{}", std::process::id()));
        std::fs::create_dir_all(&ws).expect("create workspace");
        let gate = Arc::new(RecordingGate::new());
        let engine = ExecutionEngine::new(ws.clone(), gate.clone()).expect("init engine");

        let err = engine
            .run_shell("rm -fr build")
            .await
            .expect_err("destructive command must fail");

        assert!(matches!(err, ExecError::PolicyBlocked { .. }));
        assert_eq!(gate.calls.load(Ordering::SeqCst), 0);

        let _ = std::fs::remove_dir_all(&ws);
    }

    #[tokio::test]
    async fn oversized_command_blocks_before_calling_gate() {
        let ws = std::env::temp_dir().join(format!("exec-engine-oversize-{}", std::process::id()));
        std::fs::create_dir_all(&ws).expect("create workspace");
        let gate = Arc::new(RecordingGate::new());
        let engine = ExecutionEngine::new(ws.clone(), gate.clone()).expect("init engine");

        let big = format!("echo {}", "a".repeat(validator::MAX_COMMAND_LENGTH));
        let err = engine
            .run_shell(&big)
            .await
            .expect_err("oversized command must fail");

        assert!(matches!(err, ExecError::PolicyBlocked { .. }));
        assert_eq!(gate.calls.load(Ordering::SeqCst), 0);

        let _ = std::fs::remove_dir_all(&ws);
    }

    #[tokio::test]
    async fn fs_ops_normalize_path_and_reject_root_files_before_calling_gate() {
        let ws = std::env::temp_dir().join(format!("exec-engine-fs-test-{}", std::process::id()));
        std::fs::create_dir_all(&ws).expect("create workspace");
        let gate = Arc::new(RecordingGate::new());
        let engine = ExecutionEngine::new(ws.clone(), gate.clone()).expect("init engine");

        let err = engine
            .read_file("../../secret.txt")
            .await
            .expect_err("traversal must fail");
        assert!(matches!(err, ExecError::PolicyBlocked { .. }));
        assert_eq!(gate.calls.load(Ordering::SeqCst), 0);

        let err = engine
            .read_file(".")
            .await
            .expect_err("root file read must fail before gate");
        assert!(matches!(err, ExecError::PolicyBlocked { .. }));
        assert_eq!(gate.calls.load(Ordering::SeqCst), 0);

        let err = engine
            .write_file(".", b"x")
            .await
            .expect_err("root file write must fail before gate");
        assert!(matches!(err, ExecError::PolicyBlocked { .. }));
        assert_eq!(gate.calls.load(Ordering::SeqCst), 0);

        engine
            .write_file("sub/../notes.txt", b"hello")
            .await
            .expect("write normalized path");
        assert_eq!(
            gate.last_fs_path
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_deref(),
            Some("notes.txt")
        );

        let read = engine.read_file("./notes.txt").await.expect("read file");
        assert_eq!(read.content, b"hello");

        let _ = std::fs::remove_dir_all(&ws);
    }

    #[tokio::test]
    async fn shutdown_blocks_all_file_and_shell_operations() {
        let ws = std::env::temp_dir().join(format!("exec-engine-stop-{}", std::process::id()));
        std::fs::create_dir_all(&ws).expect("create workspace");
        let gate = Arc::new(RecordingGate::new());
        let engine = ExecutionEngine::new(ws.clone(), gate.clone()).expect("init engine");

        engine.shutdown();

        assert!(matches!(
            engine.read_file("a.txt").await,
            Err(ExecError::Denied { .. })
        ));
        assert!(matches!(
            engine.write_file("a.txt", b"x").await,
            Err(ExecError::Denied { .. })
        ));
        assert!(matches!(
            engine.list_directory(".").await,
            Err(ExecError::Denied { .. })
        ));
        assert!(matches!(
            engine.run_shell("echo hi").await,
            Err(ExecError::Denied { .. })
        ));
        assert_eq!(gate.calls.load(Ordering::SeqCst), 0);

        let _ = std::fs::remove_dir_all(&ws);
    }
}
