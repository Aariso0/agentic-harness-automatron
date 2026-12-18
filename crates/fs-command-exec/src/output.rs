use crate::fs::{
    missing_parent_dirs, open_dir_nofollow, same_dir_identity, same_file_identity,
};
use crate::{ExecError, ExecOutcome, ExecStatus, ExecutionResult, PolicyGate};
use cap_std::ambient_authority;
use cap_std::fs::{Dir, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// Default combined inline limit (64 KiB) before command output spills to disk.
pub const DEFAULT_MAX_INLINE_BYTES: usize = 64 * 1024;

/// Hard storage cap per spilled command log (16 MiB).
pub const MAX_SPILL_CAPTURE_BYTES: usize = 16 * 1024 * 1024;

const SPILL_WRITER_QUEUE: usize = 32;
const SPILL_FINISH_TIMEOUT_MS: u64 = 500;

static SPILL_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActiveStream {
    Stdout,
    Stderr,
}

enum SpillWriterMsg {
    Chunk(ActiveStream, Vec<u8>),
    Finish,
}

struct PendingSpillGuard {
    dir: Dir,
    file_name: String,
    published: Arc<AtomicBool>,
}

impl Drop for PendingSpillGuard {
    fn drop(&mut self) {
        if !self.published.load(Ordering::SeqCst) {
            let _ = self.dir.remove_file(Path::new(&self.file_name));
        }
    }
}

struct WriterResult {
    full_spill_path: Option<String>,
    storage_limit_hit: bool,
    capture_error: Option<String>,
}

struct ActiveWriter {
    tx: Option<mpsc::Sender<SpillWriterMsg>>,
    join: JoinHandle<WriterResult>,
    published: Arc<AtomicBool>,
}

/// Asynchronous bounded spill capture used by `shell.rs`.
/// Preview buffering stays in memory while disk open/write/flush runs off-thread on
/// `spawn_blocking`, guarded by `PolicyGate` authorization and automatic drop cleanup.
pub(crate) struct AsyncSpillCapture {
    workspace_root: PathBuf,
    workspace_dir: Arc<Dir>,
    gate: Arc<dyn PolicyGate>,
    preview_out: Vec<u8>,
    preview_err: Vec<u8>,
    initial_chunks: Vec<(ActiveStream, Vec<u8>)>,
    total_bytes: usize,
    writer: Option<ActiveWriter>,
    capture_error: Option<String>,
    storage_limit_hit: bool,
}

#[derive(Debug)]
pub(crate) struct CaptureOutcome {
    pub stdout_preview: String,
    pub stderr_preview: String,
    pub spill_path: Option<String>,
    pub capture_warning: Option<String>,
}

impl AsyncSpillCapture {
    pub(crate) fn new(
        workspace_root: PathBuf,
        workspace_dir: Arc<Dir>,
        gate: Arc<dyn PolicyGate>,
    ) -> Self {
        Self {
            workspace_root,
            workspace_dir,
            gate,
            preview_out: Vec::new(),
            preview_err: Vec::new(),
            initial_chunks: Vec::new(),
            total_bytes: 0,
            writer: None,
            capture_error: None,
            storage_limit_hit: false,
        }
    }

    pub(crate) async fn push_chunk(&mut self, stream: ActiveStream, chunk: &[u8]) {
        if chunk.is_empty() {
            return;
        }

        // Keep at most DEFAULT_MAX_INLINE_BYTES per stream in memory for rendering previews.
        let preview_buf = match stream {
            ActiveStream::Stdout => &mut self.preview_out,
            ActiveStream::Stderr => &mut self.preview_err,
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

        if self.writer.is_none() {
            if self.total_bytes <= DEFAULT_MAX_INLINE_BYTES {
                self.initial_chunks.push((stream, chunk.to_vec()));
                return;
            }
            if let Err(err) = self.start_writer().await {
                self.capture_error = Some(err);
                self.initial_chunks.clear();
                return;
            }
        }

        self.enqueue_chunk(stream, chunk.to_vec()).await;
    }

    /// Cancels and deletes any unpublished spill file immediately (e.g., on request cancel).
    pub(crate) async fn abort(mut self) {
        if let Some(mut writer) = self.writer.take() {
            writer.published.store(false, Ordering::SeqCst);
            drop(writer.tx.take());
            let _ = tokio::time::timeout(
                Duration::from_millis(SPILL_FINISH_TIMEOUT_MS),
                writer.join,
            )
            .await;
        }
    }

    pub(crate) async fn finish(mut self, allow_publish: bool) -> CaptureOutcome {
        let mut stdout_preview = String::from_utf8_lossy(&self.preview_out).into_owned();
        let mut stderr_preview = String::from_utf8_lossy(&self.preview_err).into_owned();

        // If lossy UTF-8 replacement expanded an unspilled output past the inline cap,
        // spill the raw buffered output before finalizing.
        if allow_publish
            && self.writer.is_none()
            && self.capture_error.is_none()
            && stdout_preview.len().saturating_add(stderr_preview.len()) > DEFAULT_MAX_INLINE_BYTES
        {
            if let Err(err) = self.start_writer().await {
                self.capture_error = Some(err);
                self.initial_chunks.clear();
            }
        }

        let mut spill_path: Option<String> = None;

        if let Some(mut writer) = self.writer.take() {
            if allow_publish && self.capture_error.is_none() {
                if let Some(tx) = writer.tx.take() {
                    let _ = tx.send(SpillWriterMsg::Finish).await;
                }
                match tokio::time::timeout(
                    Duration::from_millis(SPILL_FINISH_TIMEOUT_MS),
                    writer.join,
                )
                .await
                {
                    Ok(Ok(res)) => {
                        if res.storage_limit_hit {
                            self.storage_limit_hit = true;
                        }
                        if let Some(err) = res.capture_error {
                            self.capture_error = Some(err);
                        } else {
                            spill_path = res.full_spill_path;
                        }
                    }
                    Ok(Err(e)) => {
                        self.capture_error = Some(format!("Spill writer task panicked: {}", e));
                    }
                    Err(_) => {
                        writer.published.store(false, Ordering::SeqCst);
                        self.capture_error =
                            Some("Timed out waiting for workspace spill flush".to_string());
                    }
                }
            } else {
                writer.published.store(false, Ordering::SeqCst);
                drop(writer.tx.take());
                let _ = tokio::time::timeout(
                    Duration::from_millis(SPILL_FINISH_TIMEOUT_MS),
                    writer.join,
                )
                .await;
            }
        }

        // Enforce strict combined UTF-8 byte budget on inline previews in all cases.
        if spill_path.is_some()
            || stdout_preview.len().saturating_add(stderr_preview.len()) > DEFAULT_MAX_INLINE_BYTES
        {
            let (out_budget, err_budget) = allocate_inline_budgets(
                stdout_preview.len(),
                stderr_preview.len(),
                DEFAULT_MAX_INLINE_BYTES,
            );
            stdout_preview = truncate_utf8(&stdout_preview, out_budget).to_string();
            stderr_preview = truncate_utf8(&stderr_preview, err_budget).to_string();
        }

        let mut warnings = Vec::new();
        if let Some(err) = self.capture_error.take() {
            warnings.push(err);
        }
        if self.storage_limit_hit {
            warnings.push(format!(
                "Output exceeded the {} byte spill cap (partial capture retained)",
                MAX_SPILL_CAPTURE_BYTES
            ));
        }
        let capture_warning = if warnings.is_empty() {
            None
        } else {
            Some(warnings.join("; "))
        };

        CaptureOutcome {
            stdout_preview,
            stderr_preview,
            spill_path,
            capture_warning,
        }
    }

    async fn start_writer(&mut self) -> Result<(), String> {
        let ts_nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let pid = std::process::id();
        let seq = SPILL_SEQ.fetch_add(1, Ordering::Relaxed);
        let file_name = format!("cmd-{}-{}-{}.log", pid, ts_nanos, seq);
        let rel_path = PathBuf::from(".automatron").join("spill").join(&file_name);
        let rel_str = rel_path.to_string_lossy().into_owned();

        let missing_parents = missing_parent_dirs(Arc::clone(&self.workspace_dir), &rel_path)
            .await
            .map_err(|e| e.to_string())?;

        self.gate
            .check_write(&rel_str, 0, &missing_parents)
            .await
            .map_err(|e| format!("Spill storage authorization refused: {}", e))?;

        let (tx, rx) = mpsc::channel(SPILL_WRITER_QUEUE);
        let published = Arc::new(AtomicBool::new(false));
        let ws_root = self.workspace_root.clone();
        let ws_dir = Arc::clone(&self.workspace_dir);
        let pub_flag = Arc::clone(&published);
        let initial = std::mem::take(&mut self.initial_chunks);

        let join = tokio::task::spawn_blocking(move || {
            run_blocking_spill_writer(
                ws_root,
                ws_dir,
                file_name,
                !missing_parents.is_empty(),
                pub_flag,
                initial,
                rx,
            )
        });

        self.writer = Some(ActiveWriter {
            tx: Some(tx),
            join,
            published,
        });
        Ok(())
    }

    async fn enqueue_chunk(&mut self, stream: ActiveStream, data: Vec<u8>) {
        let Some(writer) = self.writer.as_mut() else {
            return;
        };
        let Some(tx) = writer.tx.as_ref() else {
            return;
        };
        if tx.send(SpillWriterMsg::Chunk(stream, data)).await.is_err() {
            self.capture_error = Some("Spill writer terminated unexpectedly".to_string());
        }
    }
}

fn run_blocking_spill_writer(
    workspace_root: PathBuf,
    workspace_dir: Arc<Dir>,
    file_name: String,
    allow_create_dirs: bool,
    published: Arc<AtomicBool>,
    initial_chunks: Vec<(ActiveStream, Vec<u8>)>,
    mut rx: mpsc::Receiver<SpillWriterMsg>,
) -> WriterResult {
    let (spill_dir, mut file) =
        match open_confined_spill_file(&workspace_dir, &file_name, allow_create_dirs) {
            Ok(pair) => pair,
            Err(e) => {
                return WriterResult {
                    full_spill_path: None,
                    storage_limit_hit: false,
                    capture_error: Some(e.to_string()),
                };
            }
        };

    // Guard removes the partial spill file automatically unless cleanly published below.
    let guard = PendingSpillGuard {
        dir: match spill_dir.try_clone() {
            Ok(d) => d,
            Err(e) => {
                return WriterResult {
                    full_spill_path: None,
                    storage_limit_hit: false,
                    capture_error: Some(format!("Failed to clone spill directory handle: {}", e)),
                };
            }
        },
        file_name: file_name.clone(),
        published: Arc::clone(&published),
    };

    let mut active_stream: Option<ActiveStream> = None;
    let mut bytes_written = 0usize;
    let mut storage_limit_hit = false;
    let mut capture_error: Option<String> = None;
    let mut finish_requested = false;

    let mut write_one = |stream: ActiveStream, chunk: &[u8]| {
        if capture_error.is_some() || storage_limit_hit || chunk.is_empty() {
            return;
        }
        if active_stream != Some(stream) {
            let header: &[u8] = match stream {
                ActiveStream::Stdout => b"\n=== STDOUT ===\n",
                ActiveStream::Stderr => b"\n=== STDERR ===\n",
            };
            if bytes_written.saturating_add(header.len()) > MAX_SPILL_CAPTURE_BYTES {
                storage_limit_hit = true;
                return;
            }
            if let Err(e) = file.write_all(header) {
                capture_error = Some(format!("Failed to write spill header: {}", e));
                return;
            }
            bytes_written += header.len();
            active_stream = Some(stream);
        }

        let remaining = MAX_SPILL_CAPTURE_BYTES.saturating_sub(bytes_written);
        if chunk.len() > remaining {
            if remaining > 0 {
                if let Err(e) = file.write_all(&chunk[..remaining]) {
                    capture_error = Some(format!("Failed to write spill chunk: {}", e));
                    return;
                }
                bytes_written += remaining;
            }
            storage_limit_hit = true;
            return;
        }

        if let Err(e) = file.write_all(chunk) {
            capture_error = Some(format!("Failed to write spill chunk: {}", e));
            return;
        }
        bytes_written += chunk.len();
    };

    for (stream, data) in initial_chunks {
        write_one(stream, &data);
    }

    while let Some(msg) = rx.blocking_recv() {
        match msg {
            SpillWriterMsg::Chunk(stream, data) => write_one(stream, &data),
            SpillWriterMsg::Finish => {
                finish_requested = true;
                break;
            }
        }
    }

    if !finish_requested || capture_error.is_some() {
        drop(file);
        drop(guard);
        return WriterResult {
            full_spill_path: None,
            storage_limit_hit,
            capture_error,
        };
    }

    if let Err(e) = file.flush() {
        drop(file);
        drop(guard);
        return WriterResult {
            full_spill_path: None,
            storage_limit_hit,
            capture_error: Some(format!("Failed to flush spill file: {}", e)),
        };
    }

    // Verify published pathname still resolves to the exact workspace root & written file handle.
    let verified_path = verify_published_spill_path(
        &workspace_root,
        &workspace_dir,
        &guard.dir,
        &file,
        &file_name,
    );
    drop(file);

    match verified_path {
        Ok(full_path) => {
            published.store(true, Ordering::SeqCst);
            drop(guard);
            WriterResult {
                full_spill_path: Some(full_path),
                storage_limit_hit,
                capture_error: None,
            }
        }
        Err(err) => {
            drop(guard);
            WriterResult {
                full_spill_path: None,
                storage_limit_hit,
                capture_error: Some(err),
            }
        }
    }
}

fn verify_published_spill_path(
    workspace_root: &Path,
    workspace_dir: &Dir,
    spill_dir: &Dir,
    file: &File,
    file_name: &str,
) -> Result<String, String> {
    let reopened_ws = Dir::open_ambient_dir(workspace_root, ambient_authority())
        .map_err(|e| format!("Workspace root unavailable at spill publish: {}", e))?;
    let expected_ws = workspace_dir
        .dir_metadata()
        .map_err(|e| format!("Workspace handle metadata failed: {}", e))?;
    let actual_ws = reopened_ws
        .dir_metadata()
        .map_err(|e| format!("Reopened workspace metadata failed: {}", e))?;
    if !same_dir_identity(&expected_ws, &actual_ws) {
        return Err("Workspace root changed before spill path publication".to_string());
    }

    let auto_dir = open_dir_nofollow(&reopened_ws, Path::new(".automatron"))
        .map_err(|e| format!("Spill parent invalid at publish: {}", e))?;
    let checked_spill = open_dir_nofollow(&auto_dir, Path::new("spill"))
        .map_err(|e| format!("Spill directory invalid at publish: {}", e))?;
    let expected_spill = spill_dir
        .dir_metadata()
        .map_err(|e| format!("Spill directory metadata failed: {}", e))?;
    let actual_spill = checked_spill
        .dir_metadata()
        .map_err(|e| format!("Reopened spill directory metadata failed: {}", e))?;
    if !same_dir_identity(&expected_spill, &actual_spill) {
        return Err("Spill directory changed before publication".to_string());
    }

    let entry_meta = checked_spill
        .symlink_metadata(Path::new(file_name))
        .map_err(|e| format!("Published spill entry missing: {}", e))?;
    let file_meta = file
        .metadata()
        .map_err(|e| format!("Spill file handle metadata failed: {}", e))?;
    if !same_file_identity(&entry_meta, &file_meta) {
        return Err("Spill entry replaced before publication".to_string());
    }

    workspace_root
        .join(".automatron")
        .join("spill")
        .join(file_name)
        .into_os_string()
        .into_string()
        .map_err(|_| "Spill path is not valid UTF-8".to_string())
}

/// Formats command output into an `ExecutionResult` respecting the `(truncated, spill_path)`
/// invariant while preserving `capture_warning`.
pub(crate) fn build_result_from_captured(
    status: ExecStatus,
    exit_code: Option<i32>,
    duration_ms: u64,
    outcome: CaptureOutcome,
) -> ExecOutcome<ExecutionResult> {
    let truncated = outcome.spill_path.is_some();
    let res = ExecutionResult::new(
        status,
        outcome.stdout_preview,
        outcome.stderr_preview,
        exit_code,
        duration_ms,
        truncated,
        outcome.spill_path,
    )
    .map_err(|msg| ExecError::Internal {
        message: msg.to_string(),
    })?;

    Ok(match outcome.capture_warning {
        Some(w) => res.with_capture_warning(w),
        None => res,
    })
}

fn ensure_confined_dir(
    root_dir: &Dir,
    components: &[&str],
    allow_create: bool,
) -> ExecOutcome<Dir> {
    let mut current = root_dir.try_clone().map_err(|e| ExecError::Io {
        path: ".automatron".to_string(),
        message: e.to_string(),
    })?;

    for &comp in components {
        let seg = Path::new(comp);
        if allow_create {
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
        }
        current = open_dir_nofollow(&current, seg).map_err(|e| ExecError::PolicyBlocked {
            rule: format!(
                "Spill directory component '{}' rejected (symlink or unavailable): {}",
                comp, e
            ),
        })?;
    }

    Ok(current)
}

fn open_confined_spill_file(
    workspace_dir: &Dir,
    file_name: &str,
    allow_create_dirs: bool,
) -> ExecOutcome<(Dir, File)> {
    let spill_dir =
        ensure_confined_dir(workspace_dir, &[".automatron", "spill"], allow_create_dirs)?;

    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);

    let file = spill_dir
        .open_with(Path::new(file_name), &opts)
        .map_err(|e| ExecError::Io {
            path: file_name.to_string(),
            message: format!("Failed to create spill file: {}", e),
        })?;

    Ok((spill_dir, file))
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
    use std::future::Future;
    use std::pin::Pin;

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

    struct DenyWriteGate;

    impl PolicyGate for DenyWriteGate {
        fn check_shell<'a>(
            &'a self,
            _command: &'a str,
        ) -> Pin<Box<dyn Future<Output = Result<(), ExecError>> + Send + 'a>> {
            Box::pin(async { Ok(()) })
        }

        fn check_fs<'a>(
            &'a self,
            _path: &'a str,
            is_write: bool,
        ) -> Pin<Box<dyn Future<Output = Result<(), ExecError>> + Send + 'a>> {
            Box::pin(async move {
                if is_write {
                    Err(ExecError::Denied {
                        reason: "writes disabled".to_string(),
                    })
                } else {
                    Ok(())
                }
            })
        }
    }

    fn temp_workspace(name: &str) -> (PathBuf, Arc<Dir>) {
        let dir = std::env::temp_dir().join(format!(
            "file-command-exec-output-test-{}-{}-{}",
            name,
            std::process::id(),
            SPILL_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("create temp workspace");
        let canon = std::fs::canonicalize(&dir).expect("canonicalize temp workspace");
        let cap = Dir::open_ambient_dir(&canon, ambient_authority()).expect("open dir");
        (canon, Arc::new(cap))
    }

    #[tokio::test]
    async fn inline_output_does_not_spill() {
        let (ws, dir) = temp_workspace("inline");
        let mut cap = AsyncSpillCapture::new(ws.clone(), dir, Arc::new(AllowAllGate));
        cap.push_chunk(ActiveStream::Stdout, b"ok").await;
        let res = build_result_from_captured(
            ExecStatus::Completed,
            Some(0),
            10,
            cap.finish(true).await,
        )
        .expect("inline result");

        assert!(!res.truncated());
        assert!(res.spill_path().is_none());
        assert_eq!(res.stdout(), "ok");
        assert!(!ws.join(".automatron").exists());

        let _ = std::fs::remove_dir_all(&ws);
    }

    #[tokio::test]
    async fn lossy_utf8_expansion_spills_instead_of_exceeding_inline_cap() {
        let (ws, dir) = temp_workspace("lossy-expand");
        let mut cap = AsyncSpillCapture::new(ws.clone(), dir, Arc::new(AllowAllGate));
        // 30_000 invalid UTF-8 bytes (< 64 KiB raw), which expands to 90_000 UTF-8 bytes (> 64 KiB).
        let raw = vec![0xFFu8; 30_000];
        cap.push_chunk(ActiveStream::Stdout, &raw).await;

        let res = build_result_from_captured(
            ExecStatus::Completed,
            Some(0),
            10,
            cap.finish(true).await,
        )
        .expect("lossy-expanded result");

        assert!(res.truncated());
        assert!(res.spill_path().is_some());
        assert!(res.stdout().len() + res.stderr().len() <= DEFAULT_MAX_INLINE_BYTES);

        let _ = std::fs::remove_dir_all(&ws);
    }

    #[tokio::test]
    async fn spill_respects_write_denial_and_preserves_exit_code() {
        let (ws, dir) = temp_workspace("deny-spill");
        let mut cap = AsyncSpillCapture::new(ws.clone(), dir, Arc::new(DenyWriteGate));
        let big = vec![b'x'; DEFAULT_MAX_INLINE_BYTES + 128];
        cap.push_chunk(ActiveStream::Stdout, &big).await;

        let res = build_result_from_captured(
            ExecStatus::Completed,
            Some(7),
            12,
            cap.finish(true).await,
        )
        .expect("outcome preserved even if spill denied");

        assert_eq!(res.exit_code(), Some(7));
        assert!(res.spill_path().is_none());
        assert!(res.capture_warning().is_some());
        assert!(res.stdout().len() + res.stderr().len() <= DEFAULT_MAX_INLINE_BYTES);
        assert!(!ws.join(".automatron").exists());

        let _ = std::fs::remove_dir_all(&ws);
    }

    #[tokio::test]
    async fn abort_removes_unpublished_spill_file() {
        let (ws, dir) = temp_workspace("abort");
        let mut cap = AsyncSpillCapture::new(ws.clone(), dir, Arc::new(AllowAllGate));
        let big = vec![b'x'; DEFAULT_MAX_INLINE_BYTES + 1024];
        cap.push_chunk(ActiveStream::Stdout, &big).await;
        cap.abort().await;

        let spill_dir = ws.join(".automatron").join("spill");
        if spill_dir.exists() {
            let count = std::fs::read_dir(&spill_dir).unwrap().count();
            assert_eq!(count, 0, "aborted capture must remove partial spill files");
        }

        let _ = std::fs::remove_dir_all(&ws);
    }
}