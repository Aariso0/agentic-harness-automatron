///Purpose
///Manages command output sizing and workspace-confined spill files so large outputs neither exhaust harness memory nor silently truncate.
use crate::{ExecError, ExecOutcome, ExecStatus, ExecutionResult};
use cap_std::ambient_authority;
use cap_std::fs::{Dir, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Default combined inline limit (64 KiB) before command output spills to disk.
pub const DEFAULT_MAX_INLINE_BYTES: usize = 64 * 1024;

static SPILL_SEQ: AtomicU64 = AtomicU64::new(0);

/// Formats command output into an `ExecutionResult`, spilling full `stdout`/`stderr`
/// to `<workspace_root>/.automatron/spill/` when the combined size exceeds `DEFAULT_MAX_INLINE_BYTES`.
pub(crate) async fn build_execution_result(
    workspace_root: &Path,
    status: ExecStatus,
    stdout: String,
    stderr: String,
    exit_code: Option<i32>,
    duration_ms: u64,
) -> ExecOutcome<ExecutionResult> {
    build_execution_result_with_limit(
        workspace_root,
        status,
        stdout,
        stderr,
        exit_code,
        duration_ms,
        DEFAULT_MAX_INLINE_BYTES,
    )
    .await
}

pub(crate) async fn build_execution_result_with_limit(
    workspace_root: &Path,
    status: ExecStatus,
    stdout: String,
    stderr: String,
    exit_code: Option<i32>,
    duration_ms: u64,
    max_inline_bytes: usize,
) -> ExecOutcome<ExecutionResult> {
    let total_bytes = stdout.len().saturating_add(stderr.len());
    if total_bytes <= max_inline_bytes {
        return ExecutionResult::new(status, stdout, stderr, exit_code, duration_ms, false, None)
            .map_err(|msg| ExecError::Internal {
                message: msg.to_string(),
            });
    }

    let root = workspace_root.to_path_buf();
    let stdout_clone = stdout.clone();
    let stderr_clone = stderr.clone();

    let spill_rel_path = tokio::task::spawn_blocking(move || {
        write_confined_spill(&root, &stdout_clone, &stderr_clone)
    })
    .await
    .map_err(|e| ExecError::Internal {
        message: format!("Blocking spill task failed: {}", e),
    })??;

    let full_spill_path = workspace_root.join(&spill_rel_path);
    let spill_path_str = full_spill_path
        .into_os_string()
        .into_string()
        .map_err(|os| ExecError::Io {
            path: PathBuf::from(&os).to_string_lossy().to_string(),
            message: "Spill path is not valid UTF-8".to_string(),
        })?;

    let (stdout_budget, stderr_budget) =
        allocate_inline_budgets(stdout.len(), stderr.len(), max_inline_bytes);
    let inline_stdout = truncate_utf8(&stdout, stdout_budget).to_string();
    let inline_stderr = truncate_utf8(&stderr, stderr_budget).to_string();

    ExecutionResult::new(
        status,
        inline_stdout,
        inline_stderr,
        exit_code,
        duration_ms,
        true,
        Some(spill_path_str),
    )
    .map_err(|msg| ExecError::Internal {
        message: msg.to_string(),
    })
}

fn ensure_confined_dir(root_dir: &Dir, components: &[&str]) -> ExecOutcome<Dir> {
    let mut current = root_dir.try_clone().map_err(|e| ExecError::Io {
        path: ".automatron".to_string(),
        message: e.to_string(),
    })?;

    for &comp in components {
        let seg = Path::new(comp);
        match current.create_dir(seg) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => {
                return Err(ExecError::Io {
                    path: comp.to_string(),
                    message: format!("Failed to create spill directory component: {}", e),
                });
            }
        }
        // `open_dir` refuses symlinks, blocking symlink redirection out of workspace_root.
        current = current
            .open_dir(seg)
            .map_err(|e| ExecError::PolicyBlocked {
                rule: format!(
                    "Spill directory component '{}' rejected (symlink or outside workspace): {}",
                    comp, e
                ),
            })?;
    }

    Ok(current)
}

fn write_confined_spill(workspace_root: &Path, stdout: &str, stderr: &str) -> ExecOutcome<PathBuf> {
    let root_dir =
        Dir::open_ambient_dir(workspace_root, ambient_authority()).map_err(|e| ExecError::Io {
            path: workspace_root.to_string_lossy().to_string(),
            message: format!("Failed to open workspace root: {}", e),
        })?;

    let spill_dir = ensure_confined_dir(&root_dir, &[".automatron", "spill"])?;

    let ts_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    let seq = SPILL_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = format!("cmd-{}-{}-{}.log", pid, ts_nanos, seq);

    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);

    let mut file = spill_dir
        .open_with(Path::new(&file_name), &opts)
        .map_err(|e| ExecError::Io {
            path: file_name.clone(),
            message: format!("Failed to create spill file: {}", e),
        })?;

    let write_res: std::io::Result<()> = (|| {
        file.write_all(b"=== STDOUT ===\n")?;
        file.write_all(stdout.as_bytes())?;
        if !stdout.ends_with('\n') {
            file.write_all(b"\n")?;
        }
        file.write_all(b"=== STDERR ===\n")?;
        file.write_all(stderr.as_bytes())?;
        file.flush()?;
        Ok(())
    })();

    if let Err(e) = write_res {
        let _ = spill_dir.remove_file(Path::new(&file_name));
        return Err(ExecError::Io {
            path: file_name,
            message: format!("Failed to write spill file: {}", e),
        });
    }

    Ok(PathBuf::from(".automatron").join("spill").join(file_name))
}

fn allocate_inline_budgets(
    stdout_len: usize,
    stderr_len: usize,
    max_inline_bytes: usize,
) -> (usize, usize) {
    let half = max_inline_bytes / 2;
    if stdout_len <= half {
        (stdout_len, max_inline_bytes - stdout_len)
    } else if stderr_len <= half {
        (max_inline_bytes - stderr_len, stderr_len)
    } else {
        (half, max_inline_bytes - half)
    }
}

fn truncate_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_workspace(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "file-command-exec-output-test-{}-{}-{}",
            name,
            std::process::id(),
            SPILL_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("create temp workspace");
        std::fs::canonicalize(&dir).expect("canonicalize temp workspace")
    }

    #[tokio::test]
    async fn inline_output_does_not_spill() {
        let ws = temp_workspace("inline");
        let res = build_execution_result_with_limit(
            &ws,
            ExecStatus::Completed,
            "ok".to_string(),
            String::new(),
            Some(0),
            10,
            1024,
        )
        .await
        .expect("inline result");

        assert!(!res.truncated());
        assert!(res.spill_path().is_none());
        assert_eq!(res.stdout(), "ok");
        assert!(!ws.join(".automatron").exists());

        let _ = std::fs::remove_dir_all(&ws);
    }

    #[tokio::test]
    async fn oversized_output_spills_and_preserves_utf8() {
        let ws = temp_workspace("spill");
        let stdout = "é".repeat(40);
        let stderr = "err".to_string();

        let res = build_execution_result_with_limit(
            &ws,
            ExecStatus::Completed,
            stdout.clone(),
            stderr.clone(),
            Some(0),
            20,
            20,
        )
        .await
        .expect("spilled result");

        assert!(res.truncated());
        let spill = res.spill_path().expect("spill_path must be set");
        assert!(res.stdout().len() + res.stderr().len() <= 20);
        assert_eq!(res.stderr(), "err");

        let spilled = std::fs::read_to_string(spill).expect("read spill file");
        assert!(spilled.contains(&stdout));
        assert!(spilled.contains(&stderr));

        let _ = std::fs::remove_dir_all(&ws);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn symlinked_automatron_dir_is_blocked() {
        let ws = temp_workspace("symlink");
        let outside = temp_workspace("outside");
        std::os::unix::fs::symlink(&outside, ws.join(".automatron")).expect("create symlink");

        let err = build_execution_result_with_limit(
            &ws,
            ExecStatus::Completed,
            "x".repeat(100),
            String::new(),
            Some(0),
            5,
            10,
        )
        .await
        .expect_err("symlinked spill parent must be blocked");

        assert!(matches!(err, ExecError::PolicyBlocked { .. }));
        assert!(!outside.join("spill").exists());

        let _ = std::fs::remove_dir_all(&ws);
        let _ = std::fs::remove_dir_all(&outside);
    }
}
