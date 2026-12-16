use crate::output::{self, CaptureOutcome, SpillCapture};
use crate::{validator, ExecError, ExecOutcome, ExecStatus, ExecutionResult};
use harness_bash::{
    bash, BackgroundReadResult, BashExecutor, BashParams, BashPermissionPolicy, BashResult,
    BashRunInput, BashRunResult, BashSessionConfig,
};
use harness_core::PermissionPolicy;
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, BufReader};
use tokio::process::Command;
use tokio::time::Instant;

/// Default hard wall-clock timeout for shell commands (120 seconds).
const DEFAULT_COMMAND_TIMEOUT_MS: u64 = 120_000;

/// Grace period after killing a process before force-dropping its handle.
const KILL_GRACE_MS: u64 = 250;

/// Keep `harness-bash`'s upstream `HeadTailBuffer` strictly below this cap per stream so it
/// stays memory-only and never creates secondary spill files in the system temp directory.
const HARNESS_INLINE_CAP_BYTES: usize = output::DEFAULT_MAX_INLINE_BYTES;

fn shell_program() -> &'static str {
    #[cfg(unix)]
    {
        "/bin/bash"
    }
    #[cfg(not(unix))]
    {
        "bash"
    }
}

struct WorkspaceBashExecutor {
    workspace_root: PathBuf,
    wallclock_deadline: Duration,
    spawn_error: Mutex<Option<String>>,
    timed_out: Mutex<bool>,
    capture: Mutex<Option<CaptureOutcome>>,
}

impl WorkspaceBashExecutor {
    fn new(workspace_root: PathBuf, wallclock_deadline: Duration) -> Self {
        Self {
            workspace_root,
            wallclock_deadline,
            spawn_error: Mutex::new(None),
            timed_out: Mutex::new(false),
            capture: Mutex::new(None),
        }
    }

    fn take_spawn_error(&self) -> Option<String> {
        self.spawn_error.lock().unwrap().take()
    }

    fn take_timed_out(&self) -> bool {
        *self.timed_out.lock().unwrap()
    }

    fn take_capture(&self) -> Option<CaptureOutcome> {
        self.capture.lock().unwrap().take()
    }
}

impl BashExecutor for WorkspaceBashExecutor {
    fn run<'life0, 'life1, 'async_trait>(
        &'life0 self,
        mut input: BashRunInput<'life1>,
    ) -> Pin<Box<dyn Future<Output = BashRunResult> + Send + 'async_trait>>
    where
        Self: 'async_trait,
        'life0: 'async_trait,
        'life1: 'async_trait,
    {
        Box::pin(async move {
            let mut cmd = Command::new(shell_program());
            cmd.arg("-c").arg(&input.command);
            cmd.current_dir(&input.cwd);
            cmd.env_clear();
            for (k, v) in &input.env {
                cmd.env(k, v);
            }
            cmd.stdin(Stdio::null());
            cmd.stdout(Stdio::piped());
            cmd.stderr(Stdio::piped());
            cmd.kill_on_drop(true);

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    *self.spawn_error.lock().unwrap() = Some(e.to_string());
                    return BashRunResult {
                        exit_code: None,
                        killed: false,
                        signal: None,
                    };
                }
            };

            let stdout = child.stdout.take().expect("piped stdout");
            let stderr = child.stderr.take().expect("piped stderr");
            let mut out_reader = BufReader::new(stdout);
            let mut err_reader = BufReader::new(stderr);
            let mut cancel_rx = input.cancel.clone();

            let mut out_buf = [0u8; 4096];
            let mut err_buf = [0u8; 4096];
            let mut capture = SpillCapture::new(self.workspace_root.clone());
            let mut upstream_out_bytes = 0usize;
            let mut upstream_err_bytes = 0usize;

            let deadline = Instant::now() + self.wallclock_deadline;
            let sleep = tokio::time::sleep_until(deadline);
            tokio::pin!(sleep);

            let mut wait_done = false;
            let mut exit_status: Option<std::process::ExitStatus> = None;
            let mut cancelled_or_timed_out = false;
            let mut deadline_hit = false;
            let mut out_open = true;
            let mut err_open = true;

            {
                let mut wait_fut = Box::pin(child.wait());
                while !wait_done || out_open || err_open {
                    tokio::select! {
                        biased;
                        _ = &mut sleep => {
                            deadline_hit = true;
                            cancelled_or_timed_out = true;
                            break;
                        }
                        changed = cancel_rx.changed() => {
                            if changed.is_ok() && *cancel_rx.borrow() {
                                cancelled_or_timed_out = true;
                                break;
                            }
                        }
                        r = out_reader.read(&mut out_buf), if out_open => {
                            match r {
                                Ok(0) | Err(_) => out_open = false,
                                Ok(n) => {
                                    let chunk = &out_buf[..n];
                                    capture.push_stdout(chunk);
                                    let rem = HARNESS_INLINE_CAP_BYTES.saturating_sub(upstream_out_bytes);
                                    if rem > 0 {
                                        let forward = rem.min(chunk.len());
                                        (input.on_stdout)(&chunk[..forward]);
                                        upstream_out_bytes += forward;
                                    }
                                }
                            }
                        }
                        r = err_reader.read(&mut err_buf), if err_open => {
                            match r {
                                Ok(0) | Err(_) => err_open = false,
                                Ok(n) => {
                                    let chunk = &err_buf[..n];
                                    capture.push_stderr(chunk);
                                    let rem = HARNESS_INLINE_CAP_BYTES.saturating_sub(upstream_err_bytes);
                                    if rem > 0 {
                                        let forward = rem.min(chunk.len());
                                        (input.on_stderr)(&chunk[..forward]);
                                        upstream_err_bytes += forward;
                                    }
                                }
                            }
                        }
                        status = &mut wait_fut, if !wait_done => {
                            wait_done = true;
                            exit_status = status.ok();
                        }
                    }
                }
            }

            if cancelled_or_timed_out && !wait_done {
                let _ = child.start_kill();
                let _ =
                    tokio::time::timeout(Duration::from_millis(KILL_GRACE_MS), child.wait()).await;
            }

            if deadline_hit {
                *self.timed_out.lock().unwrap() = true;
            }
            *self.capture.lock().unwrap() = Some(capture.finish());

            if cancelled_or_timed_out {
                return BashRunResult {
                    exit_code: None,
                    killed: true,
                    signal: Some("SIGKILL".to_string()),
                };
            }

            let (exit_code, signal) = match exit_status {
                Some(s) => (s.code(), signal_name(&s)),
                None => (None, None),
            };

            BashRunResult {
                exit_code,
                killed: false,
                signal,
            }
        })
    }

    fn spawn_background<'life0, 'async_trait>(
        &'life0 self,
        _command: String,
        _cwd: String,
        _env: HashMap<String, String>,
    ) -> Pin<Box<dyn Future<Output = Result<String, String>> + Send + 'async_trait>>
    where
        Self: 'async_trait,
        'life0: 'async_trait,
    {
        Box::pin(async { Err("Background jobs are disabled in fs-command-exec".to_string()) })
    }

    fn read_background<'life0, 'life1, 'async_trait>(
        &'life0 self,
        _job_id: &'life1 str,
        _since_byte: u64,
        _head_limit: usize,
    ) -> Pin<Box<dyn Future<Output = Result<BackgroundReadResult, String>> + Send + 'async_trait>>
    where
        Self: 'async_trait,
        'life0: 'async_trait,
        'life1: 'async_trait,
    {
        Box::pin(async { Err("Background jobs are disabled in fs-command-exec".to_string()) })
    }

    fn kill_background<'life0, 'life1, 'life2, 'async_trait>(
        &'life0 self,
        _job_id: &'life1 str,
        _signal: &'life2 str,
    ) -> Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'async_trait>>
    where
        Self: 'async_trait,
        'life0: 'async_trait,
        'life1: 'async_trait,
        'life2: 'async_trait,
    {
        Box::pin(async { Err("Background jobs are disabled in fs-command-exec".to_string()) })
    }

    fn close_session<'life0, 'async_trait>(
        &'life0 self,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + 'async_trait>>
    where
        Self: 'async_trait,
        'life0: 'async_trait,
    {
        Box::pin(async {})
    }
}

fn signal_name(status: &std::process::ExitStatus) -> Option<String> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status.signal().map(|s| format!("SIG{}", s))
    }
    #[cfg(not(unix))]
    {
        let _ = status;
        None
    }
}

/// Executes a shell command asynchronously with workspace-confined `cwd`, deadline-enforced
/// pipe draining, real spawn-error reporting, and single workspace spill capture.
pub(crate) async fn execute_command(
    workspace_root: &Path,
    command: &str,
) -> ExecOutcome<ExecutionResult> {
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

    let executor = Arc::new(WorkspaceBashExecutor::new(
        canonical_root.clone(),
        Duration::from_millis(DEFAULT_COMMAND_TIMEOUT_MS),
    ));

    let inner_policy = PermissionPolicy::new([cwd_str.clone()]);
    let permissions = BashPermissionPolicy::new(inner_policy).with_unsafe_bypass(true);

    let mut session = BashSessionConfig::new(
        cwd_str.clone(),
        permissions,
        Arc::clone(&executor) as Arc<dyn BashExecutor>,
    );
    session.default_inactivity_timeout_ms = Some(DEFAULT_COMMAND_TIMEOUT_MS);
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

    if let Some(spawn_msg) = executor.take_spawn_error() {
        return Err(ExecError::SpawnFailed {
            program: shell_program().to_string(),
            message: spawn_msg,
        });
    }

    let (mut status, stdout, stderr, exit_code, duration_ms) = match result {
        BashResult::Ok(ok) => (
            ExecStatus::Completed,
            ok.stdout,
            ok.stderr,
            Some(ok.exit_code),
            ok.duration_ms,
        ),
        BashResult::NonzeroExit(nz) => (
            ExecStatus::Completed,
            nz.stdout,
            nz.stderr,
            Some(nz.exit_code),
            nz.duration_ms,
        ),
        BashResult::Timeout(to) => (
            ExecStatus::TimedOut,
            to.stdout,
            to.stderr,
            None,
            to.duration_ms,
        ),
        BashResult::BackgroundStarted(bg) => {
            return Err(ExecError::Internal {
                message: format!("Unexpected background job started: {}", bg.job_id),
            });
        }
        BashResult::Error(err) => {
            return Err(ExecError::SpawnFailed {
                program: shell_program().to_string(),
                message: format!("{:?}", err.error),
            });
        }
    };

    if executor.take_timed_out() {
        status = ExecStatus::TimedOut;
    }

    let duration_ms = if duration_ms == 0 {
        fallback_duration_ms
    } else {
        duration_ms
    };

    if let Some(capture) = executor.take_capture() {
        if let Some(err_msg) = capture.capture_error {
            return Err(ExecError::Io {
                path: canonical_root
                    .join(".automatron")
                    .join("spill")
                    .to_string_lossy()
                    .to_string(),
                message: format!(
                    "Command finished (status={:?}, exit_code={:?}), but spill capture failed: {}",
                    status, exit_code, err_msg
                ),
            });
        }

        if capture.storage_limit_hit {
            let spill_desc = capture
                .spill_path
                .unwrap_or_else(|| "<unavailable>".to_string());
            return Err(ExecError::Io {
                path: spill_desc,
                message: format!(
                    "Command finished (status={:?}, exit_code={:?}), but output exceeded the {} byte spill cap (partial capture saved)",
                    status,
                    exit_code,
                    output::MAX_SPILL_CAPTURE_BYTES
                ),
            });
        }

        return output::build_result_from_captured(
            status,
            capture.stdout_preview,
            capture.stderr_preview,
            exit_code,
            duration_ms,
            capture.spill_path,
        );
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
