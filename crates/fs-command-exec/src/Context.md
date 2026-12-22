# crates/fs-command-exec — Workspace-Confined Filesystem & Shell Executor

One job: Execute policy-authorized filesystem operations (`read_file`, `write_file`, `list_directory`) and shell commands (`run_shell`) strictly confined to a canonicalized `workspace_root`, enforcing fail-fast destructive-command filtering, nonblocking no-follow file access, bounded reads, and workspace-local spill streaming.

## Inputs
- Working (this run): Incoming shell command strings, relative target paths, file write byte slices, and async `PolicyGate` authorization decisions from the root harness crate (`automatron-harness`).
- Reference (every run): `Cargo.toml` (workspace-inherited dependencies), `crates/fs-command-exec/Cargo.toml`, and `_shared/project-constraints.md` (`SACL 1.0` license constraints).

Do NOT load: Unrelated UI introspection crates, virtual input drivers, `agnt` path helpers, `cap-fs-ext`, or `fs-permission-gate` internal credential-vault code (this crate communicates with the gate strictly through the async `PolicyGate` trait).

## Submodules
- `lib.rs` — Public facade (`ExecutionEngine`, async `PolicyGate`, `ExecError`, `ExecutionResult`, `FileReadResult`, `ExecStatus`); keeps `fs`, `output`, and `shell` private (`mod`) so no caller can bypass the gate.
- `fs.rs` — Strict relative path normalization (`normalize_relative_path`), shared no-follow directory traversal (`open_dir_nofollow` verifying `symlink_metadata` + `dir_metadata` identity), Unix `O_NONBLOCK | O_NOFOLLOW` opens (`libc`) to reject FIFOs/symlinks without blocking, `5 MiB` (`MAX_READ_BYTES`) bounded reads, and strict UTF-8 `list_directory`.
- `validator.rs` — Quote-, escape-, line-continuation-, and subshell-aware shell lexer (`is_command_safe`) enforcing the "No Sudo / No Destructive" rule at command positions and option tokens (with quote-aware `$(...)` scanning and shell `-c` option-prefix termination).
- `shell.rs` — `harness-bash 0.2.1` + `harness-core 0.1.0` execution adapter (`execute_command`) backed by a custom `WorkspaceBashExecutor: BashExecutor` enforcing wall-clock deadlines across pipe draining, propagating real spawn errors as `ExecError::SpawnFailed`, stripping Windows `\\?\` verbatim prefixes (`path_for_shell`), and streaming oversized output directly to `SpillCapture`.
- `output.rs` — Workspace-confined spill-to-file engine (`SpillCapture`, `build_execution_result`, `build_result_from_captured`) using `fs::open_dir_nofollow` and `create_new(true)` inside `<workspace_root>/.automatron/spill/` (up to `16 MiB` `MAX_SPILL_CAPTURE_BYTES`), UTF-8-safe inline truncation (`64 KiB` `DEFAULT_MAX_INLINE_BYTES`), and `ExecutionResult` invariant enforcement.

## Process

1. **Engine Initialization (`ExecutionEngine::new`)**: Canonicalize `workspace_root` with `std::fs::canonicalize` and verify via `symlink_metadata` that it is a real directory. Reject missing, non-directory, or invalid roots immediately.
2. **Fail-Fast Command Validation (`validator::is_command_safe`)**: Before awaiting `PolicyGate::check_shell`, lex the command into segments (handling `'...'`, `"..."`, `\x`, `\` + newline continuations, quote-aware `$(...)`, `` `...` ``, and `eval` / `sh -c`). Stop option scanning on `sh`/`bash`/`dash`/`zsh` at `--`, the first non-option operand, or after `-c <script>` consumes its script operand. Reject privilege escalation (`sudo`, `su`, `doas`, `pkexec`, `run0`, `dzdo`, `pbrun`), disk/wipe tools (`mkfs`, `mkfs.*`, `dd`, `shred`, `wipefs`, `fdisk`, `parted`, `sfdisk`, `format`), dynamic `$VAR` executable names, unclosed quotes, and recursive `rm` / `chmod` / `chown` option variants (`-r`, `-R`, `-fr`, `-rfv`, `--recursive` before `--`).
3. **Relative Path Normalization (`fs::normalize_relative_path`)**: Before awaiting `PolicyGate::check_fs`, reject empty paths, absolute paths, `RootDir`, Windows `Prefix`, and `..` traversals escaping the root, producing a normalized relative `PathBuf` to pass to the gate.
4. **Async PolicyGate Authorization (`PolicyGate::check_shell` / `check_fs`)**: `.await` the injected `Arc<dyn PolicyGate>` at execution time (returning `Pin<Box<dyn Future<...> + Send + 'a>>`). Propagate `ExecError::Denied`, `ExecError::PendingConsent`, or `ExecError::PolicyBlocked` without executing OS calls.
5. **Confined Filesystem Execution (`fs.rs`)**: Anchor a `cap_std::fs::Dir` handle at `workspace_root` (`ambient_authority()`) and traverse every directory segment via `open_dir_nofollow`.
   - `read_file`: Open with `O_NONBLOCK | O_NOFOLLOW` on Unix, verify `meta.is_file()` on the opened descriptor (rejecting FIFOs/special files immediately), and read at most `MAX_READ_BYTES + 1` bytes via `Read::take`.
   - `write_file`: Create missing parent segments, open each via `open_dir_nofollow`, open the target with `O_NONBLOCK | O_NOFOLLOW` on Unix, verify `meta.is_file()`, write, and flush.
   - `list_directory`: Walk segments with `open_dir_nofollow`, read entries, reject non-UTF-8 entry names via `into_string()`, and return sorted names.
6. **Shell Execution (`shell.rs`)**: Re-run `validator::is_command_safe` for defense in depth, canonicalize `workspace_root`, strip Windows `\\?\` verbatim prefixes via `path_for_shell`, scope `harness_core::PermissionPolicy::new([cwd_str])` with `BashPermissionPolicy::new(...).with_unsafe_bypass(true)`, and run `harness_bash::bash` with `WorkspaceBashExecutor` (`120s` deadline enforced across both `child.wait()` and pipe draining, `kill_on_drop(true)`).
7. **Confined Spill Capture & Output Assembly (`output.rs`)**:
   - During execution, `SpillCapture` buffers up to `64 KiB` (`DEFAULT_MAX_INLINE_BYTES`) inline; if exceeded, it opens `<workspace_root>/.automatron/spill/cmd-<pid>-<unix_nanos>-<seq>.log` via `open_dir_nofollow` + `create_new(true)` and streams all subsequent bytes up to `16 MiB` (`MAX_SPILL_CAPTURE_BYTES`).
   - If spawning fails, return `ExecError::SpawnFailed` directly (never `Completed` with `-1`). If spill capture fails or hits the `16 MiB` storage limit, return `ExecError::Io` preserving `(status, exit_code)` in the error message rather than returning an incomplete preview as a complete spill.
   - Otherwise, truncate inline `stdout`/`stderr` at UTF-8 character boundaries (`truncate_utf8`) and return `ExecutionResult::new` enforcing `truncated == spill_path.is_some()`.

## Outputs
- `ExecOutcome<ExecutionResult>` (`run_shell`), `ExecOutcome<FileReadResult>` (`read_file`), `ExecOutcome<()>` (`write_file`), `ExecOutcome<Vec<String>>` (`list_directory`).
- `ExecError`: `Denied { reason }`, `PendingConsent { request_id }`, `PolicyBlocked { rule }`, `SpawnFailed { program, message }`, `Io { path, message }`, or `Internal { message }`.
- Workspace-confined spill log written to `<workspace_root>/.automatron/spill/cmd-<pid>-<unix_nanos>-<seq>.log` whenever output exceeds `64 KiB`.

## Human Check
- `ExecutionEngine` delegates all runtime operator approval/denial decisions asynchronously to the caller-supplied `PolicyGate` (`FsPermissionGate`), returning `ExecError::PendingConsent` or `ExecError::Denied` without executing OS actions, and fails fast via `validator` / `normalize_relative_path` so prohibited commands or path escapes never trigger unnecessary consent prompts.

## Warnings for Future Agents (What Failed & What NOT to Do)
1. **Never import `agnt::path::clean`, `cap-fs-ext`, or rely on `Path::starts_with` for confinement**: `agnt 0.3.2` exports no `path` module, `cap-fs-ext` is not in the workspace dependencies, and `cap-std 3.4.6`'s `Dir::open_dir` follows relative symlinks inside the directory. Always use `normalize_relative_path` + `fs::open_dir_nofollow` (`symlink_metadata` + `dir_metadata` identity check) (`fs.rs`, `output.rs`).
2. **Never open workspace files without `O_NONBLOCK | O_NOFOLLOW` on Unix**: Blocking opens on an authorized FIFO (no writer on read, no reader on write) stall `spawn_blocking` threads permanently even if the async future is dropped (`fs.rs`).
3. **Never substitute directory entry names with `to_string_lossy()`**: Distinct non-UTF-8 Unix filenames collapse to the same replacement string; return `ExecError::Io` via `into_string()` (`fs.rs`).
4. **Never make `PolicyGate` synchronous again**: `FsPermissionGate::check_permission` is `async` and awaits `RwLock` + operator consent channels. Calling `Handle::block_on` from async `ExecutionEngine` panics in Tokio; keep `PolicyGate` returning boxed `Future`s (`lib.rs`).
5. **Never switch `shell.rs` back to `harness_bash::default_executor()` (`LocalBashExecutor`)**: `LocalBashExecutor` swallows spawn failures into `NonzeroExit(-1)`, drains pipes past the wall-clock deadline without polling cancellation, and truncates >1 MiB output before `output.rs` sees it. Keep `WorkspaceBashExecutor` (`shell.rs`).
6. **Never pass Windows `\\?\` verbatim UNC paths to `bash`**: `canonicalize` on Windows prepends `\\?\`, which breaks Git Bash / MSYS path resolution. Always convert `cwd` through `path_for_shell` (`shell.rs`).
7. **Never call `tokio::fs::read` before checking `MAX_READ_BYTES`**: Whole-file `fs::read` loads multi-GB files into RAM before slicing (OOM), casts `u64` to `usize`, and panics on shrinking files. Keep `file.take((MAX_READ_BYTES + 1) as u64)` (`fs.rs`).
8. **Never make `fs`, `shell`, or `output` `pub mod`, or expose `ExecutionResult` fields as `pub`**: Public submodules bypass `PolicyGate` and `validator`, and public fields bypass `ExecutionResult::new` invariants (`lib.rs`).
9. **Never close `read_paren_subshell` on quoted `)` or keep scanning `sh -c` args past the script**: `echo "$(printf ')')"` and `bash -c 'printf "%s\n" "$1"' label -c format` are valid commands (`validator.rs`).
10. **Never map spill-capture failures, storage-limit losses, or `ExecutionResult::new` errors to `ExecError::PolicyBlocked`**: Use `ExecError::Io` (preserving `status` and `exit_code` context) or `ExecError::Internal` (`lib.rs`, `output.rs`, `shell.rs`).
11. **Keep `Cargo.toml`, `Cargo.lock`, and `cargo fmt -p fs-command-exec` in sync**: CI runs `cargo test --workspace --all-targets --locked` (`.github/workflows/rust.yml`). Do **not** run `cargo fmt --all` blindly (unrelated repo files like `tests/release_automation.rs` have pre-existing formatting diffs—scope formatting to `-p fs-command-exec`).