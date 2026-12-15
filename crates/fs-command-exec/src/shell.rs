///Purpose
///Wraps harness-bash to execute validated commands asynchronously with workspace-confined cwd, wall-clock timeouts, and output.rs spill handling.
use crate::{output, validator, ExecError, ExecOutcome, ExecStatus, ExecutionResult};
use harness_bash::{
    bash, default_executor, BashParams, BashPermissionPolicy, BashResult, BashSessionConfig,
};
use harness_core::PermissionPolicy;
use std::path::Path;
use tokio::time::Instant;

/// Default hard wall-clock timeout for shell commands (120 seconds).
const DEFAULT_COMMAND_TIMEOUT_MS: u64 = 120_000;

/// Cap `harness-bash`'s internal inline buffer at 1 MiB so normal commands keep full output
/// for `output::build_execution_result` to spill inside `<workspace>/.automatron/spill`.
const HARNESS_INLINE_CAP_BYTES: usize = 1024 * 1024;

/// Executes a shell command asynchronously with workspace-confined `cwd` and output spilling.
pub(crate) async fn execute_command(
    workspace_root: &Path,
    command: &str,
) -> ExecOutcome<ExecutionResult> {
    // Defense in depth: fail fast even if called internally without `ExecutionEngine::run_shell`.
    if !validator::is_command_safe(command) {
        return Err(ExecError::PolicyBlocked {
            rule: "Command flagged by internal blocklist as destructive or unauthorized."
                .to_string(),
        });
    }

    let canonical_root =
        tokio::fs::canonicalize(workspace_root)
            .await
            .map_err(|e| ExecError::Io {
                path: workspace_root.to_string_lossy().to_string(),
                message: format!("Failed to canonicalize workspace root: {}", e),
            })?;

    let cwd_str = path_for_shell(&canonical_root).map_err(|msg| ExecError::Io {
        path: canonical_root.to_string_lossy().to_string(),
        message: msg,
    })?;

    // Scope `harness-core`'s workspace guard to `canonical_root`; bypass only the internal
    // `PermissionHook` requirement because `ExecutionEngine` already ran `PolicyGate`.
    let inner_policy = PermissionPolicy::new([cwd_str.clone()]);
    let permissions = BashPermissionPolicy::new(inner_policy).with_unsafe_bypass(true);

    let mut session = BashSessionConfig::new(cwd_str.clone(), permissions, default_executor());
    session.wallclock_backstop_ms = Some(DEFAULT_COMMAND_TIMEOUT_MS);
    session.max_output_bytes_inline = Some(HARNESS_INLINE_CAP_BYTES);

    let params = BashParams {
        command: command.to_string(),
        cwd: Some(cwd_str),
        timeout_ms: Some(DEFAULT_COMMAND_TIMEOUT_MS),
        description: None,
        background: Some(false),
        env: None,
    };

    let params_value = serde_json::to_value(params).map_err(|e| ExecError::Internal {
        message: format!("Failed to serialize BashParams: {}", e),
    })?;

    let start = Instant::now();
    let result = bash(params_value, &session).await;
    let fallback_duration_ms = start.elapsed().as_millis().min(u64::MAX as u128) as u64;

    let (status, stdout, stderr, exit_code, duration_ms, byte_capped) = match result {
        BashResult::Ok(ok) => (
            ExecStatus::Completed,
            ok.stdout,
            ok.stderr,
            Some(ok.exit_code),
            ok.duration_ms,
            ok.byte_cap || ok.log_path.is_some(),
        ),
        BashResult::NonzeroExit(nz) => (
            ExecStatus::Completed,
            nz.stdout,
            nz.stderr,
            Some(nz.exit_code),
            nz.duration_ms,
            nz.byte_cap || nz.log_path.is_some(),
        ),
        BashResult::Timeout(to) => (
            ExecStatus::TimedOut,
            to.stdout,
            to.stderr,
            None,
            to.duration_ms,
            to.log_path.is_some(),
        ),
        BashResult::BackgroundStarted(bg) => {
            return Err(ExecError::Internal {
                message: format!("Unexpected background job started: {}", bg.job_id),
            });
        }
        BashResult::Error(err) => {
            return Err(ExecError::SpawnFailed {
                program: "bash".to_string(),
                message: format!("{:?}", err.error),
            });
        }
    };

    let duration_ms = if duration_ms == 0 {
        fallback_duration_ms
    } else {
        duration_ms
    };

    // Ensure truncation is never silent if `harness-bash` hit its internal byte cap.
    if byte_capped && stdout.len().saturating_add(stderr.len()) <= output::DEFAULT_MAX_INLINE_BYTES
    {
        let limit = stdout.len().saturating_add(stderr.len()).saturating_sub(1);
        return output::build_execution_result_with_limit(
            &canonical_root,
            status,
            stdout,
            stderr,
            exit_code,
            duration_ms,
            limit,
        )
        .await;
    }

    output::build_execution_result(
        &canonical_root,
        status,
        stdout,
        stderr,
        exit_code,
        duration_ms,
    )
    .await
}

fn path_for_shell(path: &Path) -> Result<String, String> {
    let raw = path
        .to_str()
        .ok_or_else(|| "Workspace root path is not valid UTF-8".to_string())?;

    #[cfg(windows)]
    {
        if let Some(stripped) = raw.strip_prefix(r"\\?\UNC\") {
            return Ok(format!(r"\\{}", stripped));
        }
        if let Some(stripped) = raw.strip_prefix(r"\\?\") {
            return Ok(stripped.to_string());
        }
    }

    Ok(raw.to_string())
}
