///Purpose
///Defines the crate's public contract: error taxonomy, result types, PolicyGate trait, and the ExecutionEngine coordinator. Internal execution modules (fs, output, shell) are private (mod), while validator is pub mod for pure command inspection.
///Core Implementation Details
///ExecutionEngine::new(workspace_root, gate): Canonicalizes workspace_root with std::fs::canonicalize and checks symlink_metadata(...).is_dir() at construction time, returning ExecOutcome<Self> so downstream modules never operate on a relative, missing, or symlinked root.
///ExecutionResult::new(...): Rejects mismatched (truncated, spill_path) combinations (true with None, or false with Some(...)). Private fields ensure callers cannot mutate or bypass this invariant after construction.
///Authorization Order:
///run_shell: validator::is_command_safe -> gate.check_shell -> shell::execute_command.
///read_file / write_file / list_directory: fs::normalize_relative_path -> gate.check_fs -> fs::*.
mod fs;
mod output;
mod shell;
pub mod validator;

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use thiserror::Error;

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
        })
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
}

/// Primary coordinator holding a canonicalized workspace root and policy gate.
pub struct ExecutionEngine {
    workspace_root: PathBuf,
    gate: Arc<dyn PolicyGate>,
}

impl ExecutionEngine {
    /// Creates an `ExecutionEngine` after canonicalizing and verifying `workspace_root` is a directory.
    pub fn new(workspace_root: PathBuf, gate: Arc<dyn PolicyGate>) -> ExecOutcome<Self> {
        let canonical_root = std::fs::canonicalize(&workspace_root).map_err(|e| ExecError::Io {
            path: workspace_root.to_string_lossy().to_string(),
            message: format!("Failed to canonicalize workspace root: {}", e),
        })?;

        let meta = std::fs::symlink_metadata(&canonical_root).map_err(|e| ExecError::Io {
            path: canonical_root.to_string_lossy().to_string(),
            message: e.to_string(),
        })?;
        if !meta.is_dir() {
            return Err(ExecError::Io {
                path: canonical_root.to_string_lossy().to_string(),
                message: "Workspace root is not a directory".to_string(),
            });
        }

        Ok(Self {
            workspace_root: canonical_root,
            gate,
        })
    }

    pub fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }

    /// Executes a shell command after fail-fast validation and `PolicyGate` authorization.
    pub async fn run_shell(&self, command: &str) -> ExecOutcome<ExecutionResult> {
        // 1. Fail fast on disallowed commands before prompting/granting via PolicyGate.
        if !validator::is_command_safe(command) {
            return Err(ExecError::PolicyBlocked {
                rule: "Command flagged by internal blocklist as destructive or unauthorized."
                    .to_string(),
            });
        }

        // 2. Ask the PolicyGate at the exact moment of execution.
        self.gate.check_shell(command).await?;

        // 3. Execute safely via harness-bash + confined output spilling.
        shell::execute_command(&self.workspace_root, command).await
    }

    /// Safely reads up to `MAX_READ_BYTES` from a workspace-confined file.
    pub async fn read_file(&self, target_path: &str) -> ExecOutcome<FileReadResult> {
        let rel = fs::normalize_relative_path(target_path)?;
        let gate_path = rel.to_string_lossy().into_owned();
        self.gate.check_fs(&gate_path, false).await?;
        fs::read_file(&self.workspace_root, &rel).await
    }

    /// Safely writes bytes to a workspace-confined file.
    pub async fn write_file(&self, target_path: &str, data: &[u8]) -> ExecOutcome<()> {
        let rel = fs::normalize_relative_path(target_path)?;
        let gate_path = rel.to_string_lossy().into_owned();
        self.gate.check_fs(&gate_path, true).await?;
        fs::write_file(&self.workspace_root, &rel, data).await
    }

    /// Safely lists sorted UTF-8 entries inside a workspace-confined directory.
    pub async fn list_directory(&self, target_path: &str) -> ExecOutcome<Vec<String>> {
        let rel = fs::normalize_relative_path(target_path)?;
        let gate_path = if rel.as_os_str().is_empty() {
            ".".to_string()
        } else {
            rel.to_string_lossy().into_owned()
        };
        self.gate.check_fs(&gate_path, false).await?;
        fs::list_directory(&self.workspace_root, &rel).await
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
                *self.last_fs_path.lock().unwrap() = Some(path.to_string());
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
    async fn fs_ops_normalize_path_before_calling_gate() {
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

        engine
            .write_file("sub/../notes.txt", b"hello")
            .await
            .expect("write normalized path");
        assert_eq!(
            gate.last_fs_path.lock().unwrap().as_deref(),
            Some("notes.txt")
        );

        let read = engine.read_file("./notes.txt").await.expect("read file");
        assert_eq!(read.content, b"hello");

        let _ = std::fs::remove_dir_all(&ws);
    }
}
