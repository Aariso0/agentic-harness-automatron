pub mod fs;
pub mod output;
pub mod shell;
pub mod validator;

use std::path::PathBuf;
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

/// The main coordinator. It holds the workspace root to safely cage the spill files.
/// We will wire up the FsPermissionGate connection here in the final step.
pub struct ExecutionEngine {
    pub workspace_root: PathBuf,
}

impl ExecutionEngine {
    pub fn new(workspace_root: PathBuf) -> Self {
        Self { workspace_root }
    }
}