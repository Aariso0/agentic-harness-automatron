use crate::fs::open_dir_nofollow;
use crate::{ExecError, ExecOutcome, ExecStatus, ExecutionResult};
use cap_std::ambient_authority;
use cap_std::fs::{Dir, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Default combined inline limit (64 KiB) before command output spills to disk.
pub const DEFAULT_MAX_INLINE_BYTES: usize = 64 * 1024;

/// Hard storage cap per spilled command log (16 MiB).
pub const MAX_SPILL_CAPTURE_BYTES: usize = 16 * 1024 * 1024;

static SPILL_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveStream {
    None,
    Stdout,
    Stderr,
}

/// Streaming bounded spill writer used by `shell.rs` so `fs-command-exec` owns
/// both the bounded inline preview (`<= DEFAULT_MAX_INLINE_BYTES` per stream) and
/// the single workspace-confined spill file (`<= MAX_SPILL_CAPTURE_BYTES`).
pub(crate) struct SpillCapture {
    workspace_root: PathBuf,
    preview_out: Vec<u8>,
    preview_err: Vec<u8>,
    initial_out: Vec<u8>,
    initial_err: Vec<u8>,
    total_bytes: usize,
    spill_dir: Option<Dir>,
    file_name: Option<String>,
    file: Option<File>,
    full_spill_path: Option<String>,
    active_stream: ActiveStream,
    bytes_written: usize,
    storage_limit_hit: bool,
    capture_error: Option<String>,
}

#[derive(Debug)]
pub(crate) struct CaptureOutcome {
    pub stdout_preview: String,
    pub stderr_preview: String,
    pub spill_path: Option<String>,
    pub storage_limit_hit: bool,
    pub capture_error: Option<String>,
}

impl SpillCapture {
    pub(crate) fn new(workspace_root: PathBuf) -> Self {
        Self {
            workspace_root,
            preview_out: Vec::new(),
            preview_err: Vec::new(),
            initial_out: Vec::new(),
            initial_err: Vec::new(),
            total_bytes: 0,
            spill_dir: None,
            file_name: None,
            file: None,
            full_spill_path: None,
            active_stream: ActiveStream::None,
            bytes_written: 0,
            storage_limit_hit: false,
            capture_error: None,
        }
    }

    pub(crate) fn push_stdout(&mut self, chunk: &[u8]) {
        self.push_chunk(ActiveStream::Stdout, chunk);
    }

    pub(crate) fn push_stderr(&mut self, chunk: &[u8]) {
        self.push_chunk(ActiveStream::Stderr, chunk);
    }

    pub(crate) fn finish(mut self) -> CaptureOutcome {
        if let Some(mut file) = self.file.take() {
            if let Err(e) = file.flush() {
                self.capture_error = Some(format!("Failed to flush spill file: {}", e));
            }
        }
        if self.capture_error.is_some() {
            if let (Some(dir), Some(name)) = (&self.spill_dir, &self.file_name) {
                let _ = dir.remove_file(Path::new(name));
            }
            self.full_spill_path = None;
        }
        CaptureOutcome {
            stdout_preview: String::from_utf8_lossy(&self.preview_out).into_owned(),
            stderr_preview: String::from_utf8_lossy(&self.preview_err).into_owned(),
            spill_path: self.full_spill_path,
            storage_limit_hit: self.storage_limit_hit,
            capture_error: self.capture_error,
        }
    }

    fn push_chunk(&mut self, stream: ActiveStream, chunk: &[u8]) {
        if chunk.is_empty() {
            return;
        }

        // Keep at most DEFAULT_MAX_INLINE_BYTES per stream in memory for rendering previews.
        let preview_buf = match stream {
            ActiveStream::Stdout => &mut self.preview_out,
            ActiveStream::Stderr => &mut self.preview_err,
            ActiveStream::None => return,
        };
        let preview_rem = DEFAULT_MAX_INLINE_BYTES.saturating_sub(preview_buf.len());
        if preview_rem > 0 {
            let take = preview_rem.min(chunk.len());
            preview_buf.extend_from_slice(&chunk[..take]);
        }

        if self.capture_error.is_some() || self.storage_limit_hit {
            return;
        }

        self.total_bytes = self.total_bytes.saturating_add(chunk.len());

        if self.file.is_none() {
            if self.total_bytes <= DEFAULT_MAX_INLINE_BYTES {
                match stream {
                    ActiveStream::Stdout => self.initial_out.extend_from_slice(chunk),
                    ActiveStream::Stderr => self.initial_err.extend_from_slice(chunk),
                    ActiveStream::None => {}
                }
                return;
            }

            if let Err(err) = self.open_spill_and_flush_buffers() {
                self.capture_error = Some(err);
                return;
            }
        }

        self.write_stream_chunk(stream, chunk);
    }

    fn open_spill_and_flush_buffers(&mut self) -> Result<(), String> {
        let (dir, file_name, file) =
            open_confined_spill_file(&self.workspace_root).map_err(|e| e.to_string())?;
        let full_path = self
            .workspace_root
            .join(".automatron")
            .join("spill")
            .join(&file_name)
            .into_os_string()
            .into_string()
            .map_err(|_| "Spill path is not valid UTF-8".to_string())?;

        self.spill_dir = Some(dir);
        self.file_name = Some(file_name);
        self.file = Some(file);
        self.full_spill_path = Some(full_path);

        let initial_out = std::mem::take(&mut self.initial_out);
        let initial_err = std::mem::take(&mut self.initial_err);
        if !initial_out.is_empty() {
            self.write_stream_chunk(ActiveStream::Stdout, &initial_out);
        }
        if !initial_err.is_empty() && self.capture_error.is_none() && !self.storage_limit_hit {
            self.write_stream_chunk(ActiveStream::Stderr, &initial_err);
        }
        if let Some(err) = self.capture_error.take() {
            return Err(err);
        }
        Ok(())
    }

    fn write_stream_chunk(&mut self, stream: ActiveStream, chunk: &[u8]) {
        if self.capture_error.is_some() || self.storage_limit_hit {
            return;
        }
        let Some(file) = self.file.as_mut() else {
            return;
        };

        if self.active_stream != stream {
            let header: &[u8] = match stream {
                ActiveStream::Stdout => b"\n=== STDOUT ===\n",
                ActiveStream::Stderr => b"\n=== STDERR ===\n",
                ActiveStream::None => b"",
            };
            if self.bytes_written.saturating_add(header.len()) > MAX_SPILL_CAPTURE_BYTES {
                self.storage_limit_hit = true;
                return;
            }
            if let Err(e) = file.write_all(header) {
                self.capture_error = Some(format!("Failed to write spill header: {}", e));
                return;
            }
            self.bytes_written += header.len();
            self.active_stream = stream;
        }

        let remaining = MAX_SPILL_CAPTURE_BYTES.saturating_sub(self.bytes_written);
        if chunk.len() > remaining {
            if remaining > 0 {
                if let Err(e) = file.write_all(&chunk[..remaining]) {
                    self.capture_error = Some(format!("Failed to write spill chunk: {}", e));
                    return;
                }
                self.bytes_written += remaining;
            }
            self.storage_limit_hit = true;
            return;
        }

        if let Err(e) = file.write_all(chunk) {
            self.capture_error = Some(format!("Failed to write spill chunk: {}", e));
            return;
        }
        self.bytes_written += chunk.len();
    }
}

/// Formats command output when the caller already produced (or did not need) a workspace spill file.
pub(crate) fn build_result_from_captured(
    status: ExecStatus,
    stdout: String,
    stderr: String,
    exit_code: Option<i32>,
    duration_ms: u64,
    spill_path: Option<String>,
) -> ExecOutcome<ExecutionResult> {
    match spill_path {
        Some(path) => {
            let (stdout_budget, stderr_budget) =
                allocate_inline_budgets(stdout.len(), stderr.len(), DEFAULT_MAX_INLINE_BYTES);
            let inline_stdout = truncate_utf8(&stdout, stdout_budget).to_string();
            let inline_stderr = truncate_utf8(&stderr, stderr_budget).to_string();
            ExecutionResult::new(
                status,
                inline_stdout,
                inline_stderr,
                exit_code,
                duration_ms,
                true,
                Some(path),
            )
            .map_err(|msg| ExecError::Internal {
                message: msg.to_string(),
            })
        }
        None => ExecutionResult::new(status, stdout, stderr, exit_code, duration_ms, false, None)
            .map_err(|msg| ExecError::Internal {
                message: msg.to_string(),
            }),
    }
}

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
        current = open_dir_nofollow(&current, seg).map_err(|e| ExecError::PolicyBlocked {
            rule: format!(
                "Spill directory component '{}' rejected (symlink or outside workspace): {}",
                comp, e
            ),
        })?;
    }

    Ok(current)
}

fn open_confined_spill_file(workspace_root: &Path) -> ExecOutcome<(Dir, String, File)> {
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

    let file = spill_dir
        .open_with(Path::new(&file_name), &opts)
        .map_err(|e| ExecError::Io {
            path: file_name.clone(),
            message: format!("Failed to create spill file: {}", e),
        })?;

    Ok((spill_dir, file_name, file))
}

fn write_confined_spill(workspace_root: &Path, stdout: &str, stderr: &str) -> ExecOutcome<PathBuf> {
    let (spill_dir, file_name, mut file) = open_confined_spill_file(workspace_root)?;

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

    #[cfg(unix)]
    #[tokio::test]
    async fn in_workspace_relative_symlink_automatron_dir_is_blocked() {
        let ws = temp_workspace("in-ws-symlink");
        let target_inside = ws.join("redirect_target");
        std::fs::create_dir_all(&target_inside).expect("create inside dir");
        std::os::unix::fs::symlink("redirect_target", ws.join(".automatron"))
            .expect("create relative symlink");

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
        .expect_err("in-workspace symlinked spill parent must be blocked");

        assert!(matches!(err, ExecError::PolicyBlocked { .. }));
        assert!(!target_inside.join("spill").exists());

        let _ = std::fs::remove_dir_all(&ws);
    }
}
