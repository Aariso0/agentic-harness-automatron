# src/fs_permissions — FS Permission Gate Policy Enforcement

One job: Intercept filesystem calls and shell-execution requests and route them through policy enforcement — a General Consent Gate (Tier 1) for ordinary out-of-scope access and unapproved shell commands, and a Credential Gate (Tier 2) for high-risk and explicitly-denied paths — then write synchronous audit records.

## Inputs
- Working (this run): Incoming target paths/commands and operations (`Read`, `Write`, `Delete`, `CreateDir`, `Execute`), plus async `PolicyGate` calls from `fs_command_exec::ExecutionEngine` via `FsGateAdapter`.
- Reference (every run): `config/permissions.json` (baseline scope), `_shared/project-constraints.md`.

Do NOT load: Unrelated UI introspection, virtual input drivers, or external shell subprocess execution internals (`shell.rs` / `fs.rs` inside `crates/fs-command-exec`).

## Submodules
- `mod.rs` — Main `FsPermissionGate` facade, tier dispatch (`check_permission`, `check_shell_permission`), and the two gate flows.
- `allowlist.rs` — Glob evaluation, restricted-path scanning, session credential grants, exact-command shell allowlisting (`check_shell` / `expand_allowed_shell`), and file scope expansion.
- `consent.rs` — Async pause/resume operator consent bridge (`ChannelConsentBridge`, `ConsentHandler`) and the `SecretManager` / `PasswordVault` credential authority.
- `audit.rs` — Synchronous crash-safe audit logging to `audit/audit.log` via `std::fs` and `sync_data()`.
- `gate_adapter.rs` — Async `FsGateAdapter` implementing `fs_command_exec::PolicyGate`, anchoring relative paths to `workspace_root` and mapping `PermissionDecision` to `ExecError`.

## Process

1. **Absolute Floor (absolute)**: two independent layers, neither relaxable by config or credential. (a) `rullama_permission::PolicyEngine::with_defaults()` — its `Deny` **and** `DenyWithMessage` verdicts are both final (applied via `PolicyRequest::for_file` for paths and `PolicyRequest::for_tool("bash")` for shell); (b) `allowlist::is_credential_material`, a non-configurable name-based predicate covering `*.key`, `*.pem`, `*.p12`, `id_rsa`, `.netrc`, `.env` and friends that the engine returns `Allow` for. Audited as `denied_by_policy`.
2. **Capability Kill-Switch (absolute)**: A globally disabled capability (`can_delete`, `can_create_dirs`, `can_execute_shell`) denies immediately. This is the only `AllowCheckResult::Denied` outcome (alongside empty shell commands or routing `Execute` into `check_path`) and is non-promptable. Audited as `denied_capability_disabled`.
3. **Session Credential Grant (files)**: If a valid credential already unlocked this exact path earlier in the session, grant immediately without re-prompting. Checked *before* the restricted scan, otherwise the grant would never take effect.
4. **Restricted-Path Scan (files)**: Evaluate against `denied_paths` first, then `high_risk_paths`. A match routes to the **Credential Gate** (Tier 2) instead of the allow-list. `denied_paths` wins classification when a path matches both.
5. **Allowlist Check**:
   - Files: Evaluate against operation-specific allow patterns (`read_paths` or `write_paths`). If matched, grant immediately.
   - Shell (`check_shell_permission`): Evaluate trimmed exact command against `allowed_shell_commands`. If matched, grant immediately.
6. **Credential Gate (Tier 2, files)**: Prompt with `requires_password: true`, then validate the presented credential **synchronously inside the gate** against its own `SecretManager`. Success records a session-scoped, exact-path grant; failure audits `denied_high_risk_auth_failed`.
7. **General Consent Gate (Tier 1, files & shell)**: For unrestricted out-of-scope paths or unapproved shell commands, dispatch a `ConsentRequest` for a Yes/No (`PathOperation::Execute` for shell). On approval, expand the session allow-list (exact + parent glob for files; exact trimmed command only for shell).
8. **Execution Bridge (`FsGateAdapter`)**: `FsGateAdapter` implements `fs_command_exec::PolicyGate` asynchronously, joins relative `check_fs` paths onto `workspace_root` (fixing `"."` / `""` to `workspace_root`), delegates `check_shell` to `check_shell_permission`, and maps `PermissionDecision` into `Result<(), ExecError>`.
9. **Synchronous Audit**: Record every decision (`Read`, `Write`, `Delete`, `CreateDir`, `Execute`) to `audit/audit.log` using synchronous I/O.

## Outputs
- `PermissionDecision`: `Granted`, `Denied { reason }`, or `PendingConsent { request_id }`.
- `FsGateAdapter`: `Result<(), fs_command_exec::ExecError>` (`Ok(())`, `ExecError::Denied`, or `ExecError::PendingConsent`).
- Durable JSONL log entry appended to `audit/audit.log`, including `granted_credential_override` and `"execute"` operations for non-repudiation.

## Human Check
- Human operator acts as the runtime decision gate (via `ChannelConsentBridge` -> IPC) for all out-of-scope consent prompts, unapproved shell commands, and Credential Gate challenges.

## Warnings for Future Agents (What Failed & What NOT to Do)
1. **Never use native `async fn` inside `ConsentHandler`**: Rust 2021 RPITIT produces non-dyn-compatible traits (`E0038`). Retain `#[async_trait]` from the `async-trait` crate so `Arc<dyn ConsentHandler>` can be stored in the gate.
2. **Never make `PolicyGate` / `FsGateAdapter` synchronous**: `FsPermissionGate::check_permission` and `check_shell_permission` await `RwLock` and `ConsentHandler` (up to 120s/300s). Calling `Handle::block_on` inside async `ExecutionEngine` panics in Tokio; keep `PolicyGate` returning boxed `Future`s (`Pin<Box<dyn Future<...> + Send + 'a>>`).
3. **Never pass bare relative paths from `ExecutionEngine` into `FsPermissionGate`**: `ExecutionEngine` passes normalized relative paths (e.g. `"notes/todo.txt"`). For files that do not exist yet, `AllowList::normalize_candidates` falls back to `std::env::current_dir()`, which may differ from `workspace_root`. Always join `workspace_root` inside `FsGateAdapter::check_fs`.
4. **Never expand shell commands with wildcard globs**: `apply_shell_expansion` / `expand_allowed_shell` must add only the exact trimmed command string—never a prefix or `*` pattern (`echo ok` must not unlock `echo ok && id`).
5. **Never pass `PathOperation::Execute` to `AllowList::check_path`**: File glob matching only applies to `Read`/`Write`/`Delete`/`CreateDir`; shell commands must always go through `check_shell` / `check_shell_permission`.
6. **Never expand file scope by appending `/**` to individual files**: Appending `/**` to `/path/to/file.ext` generates `/path/to/file.ext/**`, which breaks glob matching for sibling files. When expanding from a file, always add both the exact path and its parent directory wildcard `<parent>/**`. Only add a self-glob when the path is a real directory — see `scope_patterns_for` in `mod.rs`.
7. **Never match only `PolicyAction::Deny` at the floor**: the engine reports its "files containing 'secret' in the path" rule as `DenyWithMessage`, which is a denial too. Matching only `Deny` grants those paths with no prompt and a `granted_allowed` audit outcome. Match both variants.
8. **Never assume `rullama-permission` blocks private keys or bash commands by default**: measured against `rullama-permission` 0.12.0, `PolicyEngine::with_defaults()` returns `Allow` for `*.key`, `*.pem`, `*.p12`, `.netrc`, and `id_rsa`, and returns `AllowWithAudit` for `ToolCategory::Bash` (`audit_bash`). That is why both `is_credential_material` and `AllowList::check_shell` + `ConsentHandler` exist.
9. **Keep each security property in exactly one place**: credential-material *files* are owned by the floor; sensitive *directories* (`**/.ssh/**`, `**/.aws/**`, `**/.gnupg/**`, `**/.kube/**`, `**/.docker/**`) are owned by `denied_paths`. Putting a pattern in both makes the config assert the opposite of the behaviour.
10. **Synchronous durability is mandatory**: Never replace `std::fs` and `sync_data()` in `audit.rs` with buffered/async writers. Logs must survive unexpected harness crashes.
11. **Never let a `denied_paths` match reach the General Consent Gate**: That flow widens scope via a parent-directory glob, which would silently release a deny without a credential. `handle_consent_flow` asserts this as defence in depth.
12. **Session credential grants must never be serialized**: They live in `AllowList::credential_grants`, deliberately outside `AllowListConfig`, so `config/permissions.json` stays a factory baseline. There is a unit test asserting this.
13. **A file-scoped credential grant must not unlock siblings**: Grants are exact-path by design. Widening them is a privilege-escalation bug, not a convenience.
14. **Never use `credential` or `secret` in a test path**: both are engine-denied before any harness logic runs. Use neutral names like `settings.json` or `archive.bin`. Note this also means the shipped `config/secrets/**` entries are shadowed by the floor.

## Submodules
- `mod.rs` — Main `FsPermissionGate` facade, tier dispatch, fail-closed durable audit checks, atomic persistent saves, and the two gate flows.
- `allowlist.rs` — Glob evaluation, restricted-path scanning, credential grants, isolated session vs. persistent rules, and exact untrimmed shell command allowlisting.
- `consent.rs` — Async pause/resume operator consent bridge and the `SecretManager` / `PasswordVault` credential authority.
- `audit.rs` — Synchronous crash-safe audit logging to `audit/audit.log` via `std::fs` and `sync_data()`.
- `gate_adapter.rs` — `FsGateAdapter` implementing `fs_command_exec::PolicyGate` (`check_shell`, `check_fs`, and `check_write` enforcing `max_write_size` + `CreateDir` on missing parents).

## Shell Execution & Known Architecture Tradeoff (— CWE-653)
- **Opt-in default:** `AllowListConfig.can_execute_shell` defaults to `false` (both when omitted from `permissions.json` and via `Default`), and `fs.run_shell` is omitted from the Unix `McpHost` allowlist unless explicitly enabled.
- **Explicit security tradeoff:** Admitted shell commands run via `fs_command_exec` with `workspace_root` as their starting working directory and a sanitized environment (`AUTOMATRON_OPERATOR_PASSWORD` scrubbed before runtime startup and `AUTOMATRON_*` stripped at spawn), **but without an OS filesystem sandbox**. Once `bash` starts, child file syscalls do **not** call back into `FsPermissionGate` (`CWE-653`). Operators enabling `"can_execute_shell": true` accept that approved shell commands exercise the daemon account's host OS privileges and should run the daemon inside external isolation (container/VM/restricted OS user) when running untrusted repos or agents.
- **Alternative (Option B, future work):** Wrapping `bash` in Linux `bwrap` or Landlock when shell is enabled was deferred to keep CI/container portability and avoid extra dependencies; re-evaluate if host-level untrusted shell execution is required later.

## Additional Invariants
1. **Session vs. Persistent Isolation:** Session-scoped path/command approvals are kept in memory separate from `AllowListConfig` so a later `Persistent` approval never leaks session grants to `config/permissions.json`.
2. **Fail-Closed Audit & Save:** Every `Granted` decision requires `audit.log` write + `sync_data()` to succeed; `Persistent` approvals atomically write via temp-file + `sync_all()` + rename before mutating in-memory persistent state, failing closed on error.
3. **Write Limits & Parent Creation:** `FsGateAdapter::check_write` enforces `AllowListConfig.max_write_size` and evaluates `PathOperation::CreateDir` on any missing parent directories before checking `PathOperation::Write`.


| `cap-std` | `"3"` → resolves `3.4.6` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | ✅ audited 2026-12-18 | Used by `fs-command-exec`; transitive `0.x` crates in `Cargo.lock`: `ambient-authority 0.0.2`, `fs-set-times 0.20.4`, `io-extras 0.18.4`, `maybe-owned 0.3.4`, `winx 0.36.5`, `windows-sys 0.59.0` (all MIT / Apache-2.0 / Apache-2.0 WITH LLVM-exception). |
| `libc` | `"=0.2.189"` → resolves `0.2.189` | `MIT OR Apache-2.0` | ✅ audited 2026-12-18 | Unix-only direct dependency of `fs-command-exec`; pinned with `=` per 0.x policy. |