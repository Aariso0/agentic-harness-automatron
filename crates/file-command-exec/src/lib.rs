pub mod fs;
pub mod output;
pub mod shell;
pub mod validator;

use std::path::PathBuf;
use std::sync::Arc;
use thiserror::Error;

/// A unified result type for all execution operations.
pub type ExecOutcome<T> = Result<T, ExecError>;

/// Explicit error shapes ensuring we never confuse a security block with a failed command.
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
}

#[derive(Debug, PartialEq)]
pub enum ExecStatus {
    Completed,
    TimedOut,
    Killed { signal: String },
}

/// The artifact specifically for shell commands.
#[derive(Debug)]
pub struct ExecutionResult {
    pub status: ExecStatus,
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub duration_ms: u64,
    pub truncated: bool,
    pub spill_path: Option<String>,
}

impl ExecutionResult {
    /// Safely constructs the result and enforces the spill_path invariant.
    pub fn new(
        status: ExecStatus,
        stdout: String,
        stderr: String,
        exit_code: Option<i32>,
        duration_ms: u64,
        truncated: bool,
        spill_path: Option<String>,
    ) -> Result<Self, &'static str> {
        // Enforce the rule: Truncation is never silent.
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
}

/// The artifact specifically for file reads (handles binary safely).
#[derive(Debug)]
pub struct FileReadResult {
    pub content: Vec<u8>,
    pub truncated: bool,
    pub byte_count: usize,
}

/// Dependency Inversion: This allows the ExecutionEngine to talk to the FsPermissionGate 
/// in your root crate without causing a circular dependency.
pub trait PolicyGate: Send + Sync {
    /// Evaluates if the shell command is authorized. Returns `Ok(())` or an `ExecError`.
    fn check_shell(&self, command: &str) -> Result<(), ExecError>;
    
    /// Evaluates if the file operation is authorized. Returns `Ok(())` or an `ExecError`.
    fn check_fs(&self, path: &str, is_write: bool) -> Result<(), ExecError>;
}

/// The main coordinator. It holds the workspace root to safely cage the spill files.
pub struct ExecutionEngine {
    pub workspace_root: PathBuf,
    pub gate: Arc<dyn PolicyGate>,
}

impl ExecutionEngine {
    pub fn new(workspace_root: PathBuf, gate: Arc<dyn PolicyGate>) -> Self {
        Self { workspace_root, gate }
    }

    /// Executes a shell command securely.
    pub async fn run_shell(&self, command: &str) -> ExecOutcome<ExecutionResult> {
        // 1. The Confused Deputy Fix: Ask the manager at the exact moment of execution
        self.gate.check_shell(command)?;

        // 2. The Sandbox Filter: Block sudo and destructive commands
        if !validator::is_command_safe(command) {
            return Err(ExecError::PolicyBlocked {
                rule: "Command flagged by internal blocklist as destructive or unauthorized.".to_string(),
            });
        }

        // 3. Execute safely via harness-bash
        shell::execute_command(&self.workspace_root, command).await
    }

    /// Safely reads a file's contents into a byte array.
    pub async fn read_file(&self, target_path: &str) -> ExecOutcome<FileReadResult> {
        self.gate.check_fs(target_path, false)?;
        fs::read_file(&self.workspace_root, target_path).await
    }

    /// Safely writes a byte array to a file.
    pub async fn write_file(&self, target_path: &str, data: &[u8]) -> ExecOutcome<()> {
        self.gate.check_fs(target_path, true)?;
        fs::write_file(&self.workspace_root, target_path, data).await
    }
}