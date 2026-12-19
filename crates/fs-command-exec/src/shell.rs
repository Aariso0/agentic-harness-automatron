use crate::output::{self, ActiveStream, AsyncSpillCapture};
use crate::{validator, ExecError, ExecOutcome, ExecStatus, ExecutionResult, PolicyGate};
use cap_std::fs::Dir;
use std::collections::HashSet;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::watch;
use tokio::time::Instant;

/// Default hard wall-clock timeout for shell commands (120 seconds).
const DEFAULT_COMMAND_TIMEOUT_MS: u64 = 120_000;

/// Grace period after killing a process group before giving up waiting.
const KILL_GRACE_MS: u64 = 250;

const SAFE_ENV_ALLOWLIST: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "TERM",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TZ",
    "TMPDIR",
    "TEMP",
    "TMP",
    "PWD",
    "CARGO_HOME",
    "RUSTUP_HOME",
    "SYSTEMROOT",
    "COMSPEC",
    "PATHEXT",
    "WINDIR",
    "USERPROFILE",
    "LOCALAPPDATA",
    "APPDATA",
    "SYSTEMDRIVE",
    "OS",
    "NUMBER_OF_PROCESSORS",
];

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

fn collect_safe_env() -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    let allow: HashSet<&'static str> = SAFE_ENV_ALLOWLIST.iter().copied().collect();
    let mut vars = Vec::new();
    for (k, v) in std::env::vars_os() {
        let Some(k_str) = k.to_str() else {
            continue;
        };
        let upper = k_str.to_ascii_uppercase();
        if upper == "AUTOMATRON_OPERATOR_PASSWORD" || upper.starts_with("AUTOMATRON_") {
            continue;
        }
        if allow.contains(upper.as_str()) {
            vars.push((k, v));
        }
    }
    vars
}

/// Ensures that dropping an in-flight shell future kills the entire child process group.
struct ProcessGroupGuard {
    pid: Option<u32>,
    armed: bool,
}

impl ProcessGroupGuard {
    fn new(pid: Option<u32>) -> Self {
        Self { pid, armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }

    fn kill_tree_now(&self) {
        let Some(pid) = self.pid else {
            return;
        };
        kill_process_tree_sync(pid);
    }
}

impl Drop for ProcessGroupGuard {
    fn drop(&mut self) {
        if self.armed {
            self.kill_tree_now();
        }
    }
}

#[cfg(unix)]
fn kill_process_tree_sync(pid: u32) {
    if let Ok(pgid) = libc::pid_t::try_from(pid) {
        if pgid > 0 {
            unsafe {
                let _ = libc::kill(-pgid, libc::SIGKILL);
            }
        }
    }
}

#[cfg(windows)]
fn kill_process_tree_sync(pid: u32) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(not(any(unix, windows)))]
fn kill_process_tree_sync(_pid: u32) {}

async fn terminate_and_reap(child: &mut Child, guard: &mut ProcessGroupGuard) {
    guard.kill_tree_now();
    let _ = child.start_kill();
    let _ = tokio::time::timeout(Duration::from_millis(KILL_GRACE_MS), child.wait()).await;
    guard.disarm();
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum RunTermination {
    Completed,
    TimedOut,
    Cancelled,
}

/// Executes a shell command inside `workspace_root` with sanitized env, process-group
/// deadline/cancellation enforcement, and off-thread workspace spill capture.
pub(crate) async fn execute_command(
    workspace_root: &Path,
    workspace_dir: Arc<Dir>,
    command: &str,
    gate: Arc<dyn PolicyGate>,
    cancel_rx: watch::Receiver<bool>,
) -> ExecOutcome<ExecutionResult> {
    execute_command_with_timeout(
        workspace_root,
        workspace_dir,
        command,
        gate,
        cancel_rx,
        Duration::from_millis(DEFAULT_COMMAND_TIMEOUT_MS),
    )
    .await
}

pub(crate) async fn execute_command_with_timeout(
    workspace_root: &Path,
    workspace_dir: Arc<Dir>,
    command: &str,
    gate: Arc<dyn PolicyGate>,
    mut cancel_rx: watch::Receiver<bool>,
    timeout: Duration,
) -> ExecOutcome<ExecutionResult> {
    validator::validate_command(command)?;

    let cwd_str = path_for_shell(workspace_root).map_err(|msg| ExecError::Io {
        path: workspace_root.to_string_lossy().to_string(),
        message: msg,
    })?;

    let mut cmd = Command::new(shell_program());
    cmd.arg("-c").arg(command);
    cmd.current_dir(&cwd_str);
    cmd.env_clear();
    for (k, v) in collect_safe_env() {
        cmd.env(k, v);
    }
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    cmd.kill_on_drop(true);

    #[cfg(unix)]
    cmd.process_group(0);

    #[cfg(windows)]
    {
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        cmd.creation_flags(CREATE_NEW_PROCESS_GROUP);
    }

    let mut child = cmd.spawn().map_err(|e| ExecError::SpawnFailed {
        program: shell_program().to_string(),
        message: e.to_string(),
    })?;

    let mut guard = ProcessGroupGuard::new(child.id());

    let Some(stdout) = child.stdout.take() else {
        terminate_and_reap(&mut child, &mut guard).await;
        return Err(ExecError::Internal {
            message: "Spawned child missing piped stdout".to_string(),
        });
    };
    let Some(stderr) = child.stderr.take() else {
        terminate_and_reap(&mut child, &mut guard).await;
        return Err(ExecError::Internal {
            message: "Spawned child missing piped stderr".to_string(),
        });
    };

    let mut out_reader = BufReader::new(stdout);
    let mut err_reader = BufReader::new(stderr);
    let mut out_buf = [0u8; 4096];
    let mut err_buf = [0u8; 4096];
    let mut capture = AsyncSpillCapture::new(workspace_root.to_path_buf(), workspace_dir, gate);

    let start = Instant::now();
    let sleep = tokio::time::sleep(timeout);
    tokio::pin!(sleep);

    let mut wait_done = false;
    let mut exit_status: Option<std::process::ExitStatus> = None;
    let mut termination = RunTermination::Completed;
    let mut out_open = true;
    let mut err_open = true;

    if *cancel_rx.borrow() {
        termination = RunTermination::Cancelled;
    } else {
        let mut wait_fut = Box::pin(child.wait());
        while !wait_done || out_open || err_open {
            tokio::select! {
                biased;
                _ = &mut sleep => {
                    termination = RunTermination::TimedOut;
                    break;
                }
                changed = cancel_rx.changed() => {
                    if changed.is_ok() && *cancel_rx.borrow() {
                        termination = RunTermination::Cancelled;
                        break;
                    }
                }
                r = out_reader.read(&mut out_buf), if out_open => {
                    match r {
                        Ok(0) | Err(_) => out_open = false,
                        Ok(n) => {
                            tokio::select! {
                                biased;
                                _ = &mut sleep => {
                                    termination = RunTermination::TimedOut;
                                    break;
                                }
                                changed = cancel_rx.changed() => {
                                    if changed.is_ok() && *cancel_rx.borrow() {
                                        termination = RunTermination::Cancelled;
                                        break;
                                    }
                                }
                                _ = capture.push_chunk(ActiveStream::Stdout, &out_buf[..n]) => {}
                            }
                        }
                    }
                }
                r = err_reader.read(&mut err_buf), if err_open => {
                    match r {
                        Ok(0) | Err(_) => err_open = false,
                        Ok(n) => {
                            tokio::select! {
                                biased;
                                _ = &mut sleep => {
                                    termination = RunTermination::TimedOut;
                                    break;
                                }
                                changed = cancel_rx.changed() => {
                                    if changed.is_ok() && *cancel_rx.borrow() {
                                        termination = RunTermination::Cancelled;
                                        break;
                                    }
                                }
                                _ = capture.push_chunk(ActiveStream::Stderr, &err_buf[..n]) => {}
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

    let duration_ms = start.elapsed().as_millis().min(u64::MAX as u128) as u64;

    if termination != RunTermination::Completed {
        terminate_and_reap(&mut child, &mut guard).await;
        if termination == RunTermination::Cancelled {
            capture.abort().await;
            return output::build_result_from_captured(
                ExecStatus::Killed {
                    signal: "CANCELLED".to_string(),
                },
                None,
                duration_ms,
                output::CaptureOutcome {
                    stdout_preview: String::new(),
                    stderr_preview: String::new(),
                    spill_path: None,
                    capture_warning: Some("Command cancelled before completion".to_string()),
                },
            );
        }

        let outcome = capture.finish(true).await;
        return output::build_result_from_captured(
            ExecStatus::TimedOut,
            None,
            duration_ms,
            outcome,
        );
    }

    guard.disarm();
    let outcome = capture.finish(true).await;

    let (status, exit_code) = match exit_status {
        Some(s) => {
            if let Some(sig) = signal_name(&s) {
                (ExecStatus::Killed { signal: sig }, None)
            } else {
                (ExecStatus::Completed, s.code())
            }
        }
        None => (ExecStatus::Completed, None),
    };

    output::build_result_from_captured(status, exit_code, duration_ms, outcome)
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
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_env_strips_operator_password_and_tolerates_non_utf8() {
        let prev = std::env::var_os("AUTOMATRON_OPERATOR_PASSWORD");
        std::env::set_var("AUTOMATRON_OPERATOR_PASSWORD", "super-secret");
        let env = collect_safe_env();
        assert!(!env.iter().any(|(k, _)| {
            k.to_string_lossy()
                .eq_ignore_ascii_case("AUTOMATRON_OPERATOR_PASSWORD")
        }));
        match prev {
            Some(v) => std::env::set_var("AUTOMATRON_OPERATOR_PASSWORD", v),
            None => std::env::remove_var("AUTOMATRON_OPERATOR_PASSWORD"),
        }
    }

    #[cfg(unix)]
    mod unix_tests {
        use super::*;
        use cap_std::ambient_authority;
        use std::future::Future;
        use std::path::PathBuf;
        use std::pin::Pin;
        use std::sync::atomic::{AtomicU64, Ordering};

        static SEQ: AtomicU64 = AtomicU64::new(0);

        struct AllowAllGate;

        impl PolicyGate for AllowAllGate {
            fn check_shell<'a>(
                &'a self,
                _command: &'a str,
            ) -> Pin<Box<dyn Future<Output = Result<(), ExecError>> + Send + 'a>> {
                Box::pin(async { Ok(()) })
            }

            fn check_fs<'a>(
                &'a self,
                _path: &'a str,
                _is_write: bool,
            ) -> Pin<Box<dyn Future<Output = Result<(), ExecError>> + Send + 'a>> {
                Box::pin(async { Ok(()) })
            }
        }

        fn temp_ws(name: &str) -> (PathBuf, Arc<Dir>) {
            let dir = std::env::temp_dir().join(format!(
                "fs-cmd-shell-test-{}-{}-{}",
                name,
                std::process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir_all(&dir).expect("create temp ws");
            let canon = std::fs::canonicalize(&dir).expect("canonicalize");
            let cap = Dir::open_ambient_dir(&canon, ambient_authority()).expect("open dir");
            (canon, Arc::new(cap))
        }

        #[tokio::test]
        async fn unix_signal_termination_reports_killed_not_exit_minus_one() {
            let (ws, dir) = temp_ws("sig");
            let (_tx, rx) = watch::channel(false);
            let res = execute_command_with_timeout(
                &ws,
                dir,
                "kill -9 $$",
                Arc::new(AllowAllGate),
                rx,
                Duration::from_secs(5),
            )
            .await
            .expect("killed result");

            assert!(matches!(res.status(), ExecStatus::Killed { .. }));
            assert_eq!(res.exit_code(), None);
            let _ = std::fs::remove_dir_all(&ws);
        }

        #[tokio::test]
        async fn timeout_kills_descendant_processes_before_returning() {
            let (ws, dir) = temp_ws("tree");
            let (_tx, rx) = watch::channel(false);
            let res = execute_command_with_timeout(
                &ws,
                dir,
                "sleep 30 & wait",
                Arc::new(AllowAllGate),
                rx,
                Duration::from_millis(100),
            )
            .await
            .expect("timeout result");

            assert_eq!(res.status(), &ExecStatus::TimedOut);
            assert_eq!(res.exit_code(), None);
            let _ = std::fs::remove_dir_all(&ws);
        }
    }
}
