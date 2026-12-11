use crate::{ExecError, ExecOutcome, ExecStatus, ExecutionResult};
use std::path::Path;
use tokio::time::Instant;

/// Executes a shell command asynchronously, enforcing workspace confinement for output spills.
pub async fn execute_command(
    workspace_root: &Path,
    command: &str,
) -> ExecOutcome<ExecutionResult> {
    let start = Instant::now();
    
    // 1. Force the spill directory to be INSIDE the workspace.
    // This fixes the vulnerability where harness-bash spills to the ungated /tmp dir.
    let spill_dir = workspace_root.join(".automatron").join("spill");
    
    // Ensure the spill directory actually exists before running the command
    if let Err(e) = tokio::fs::create_dir_all(&spill_dir).await {
        return Err(ExecError::Io {
            path: spill_dir.to_string_lossy().to_string(),
            message: format!("Failed to create spill directory: {}", e),
        });
    }

    // 2. Initialize harness-bash and inject our safe spill directory
    let mut bash = harness_bash::Bash::new();
    bash.command(command)
        .spill_dir(&spill_dir);

    // 3. Execute the process asynchronously so we don't block the agent loop
    let result = bash.run().await.map_err(|e| ExecError::SpawnFailed {
        program: "bash".to_string(),
        message: e.to_string(),
    })?;

    let duration_ms = start.elapsed().as_millis() as u64;

    // 4. Map the harness-bash status to our internal ExecStatus
    let status = if result.is_timeout() {
        ExecStatus::TimedOut
    } else {
        ExecStatus::Completed
    };

    // 5. Construct our strict ExecutionResult artifact. 
    // The `.new()` constructor we wrote in lib.rs will panic if `harness-bash` 
    // claims it truncated data but fails to provide the spill_path!
    ExecutionResult::new(
        status,
        result.stdout,
        result.stderr,
        result.exit_code,
        duration_ms,
        result.truncated,
        result.spill_path.map(|p| p.to_string_lossy().to_string()),
    ).map_err(|msg| ExecError::PolicyBlocked { 
        rule: format!("Output constraint violated: {}", msg) 
    })
}