# src/permissions — Permission Gate Policy Enforcement

One job: Intercept filesystem calls against glob-based allowlists and deny-overrides, coordinate asynchronous operator consent for out-of-scope access, and write synchronous audit records.

## Inputs
- Working (this run): Incoming target paths and operations (`Read`, `Write`, `Delete`, `CreateDir`).
- Reference (every run): `config/permissions.json` (baseline scope), `_shared/project-constraints.md`.

Do NOT load: Unrelated UI introspection, virtual input drivers, or external shell subprocess code.

## Submodules
- `mod.rs` — Main `PermissionGate` facade and public coordinator.
- `allowlist.rs` — Glob evaluation, deny-override precedence logic, and scope expansion.
- `consent.rs` — Async pause/resume operator consent bridge, high-risk authentication hooks.
- `audit.rs` — Synchronous crash-safe audit logging to `audit/audit.log` via `std::fs` and `sync_data()`.

## Process
1. Path Normalization: Standardize path separators and canonicalize if existing.
2. Deny-Override Check: Evaluate against `denied_paths`. If matched, deny immediately without prompting.
3. Allowlist Check: Evaluate against operation-specific allow patterns (`read_paths` or `write_paths`). If matched, grant immediately.
4. Out-of-Scope Consent: If path is not allowed, check if path is `high_risk`. Pause execution and dispatch a `ConsentRequest` to the operator via `consent.rs`.
5. Scope Expansion: If operator approves, add pattern to current session allowlist.
6. Synchronous Audit: Record decision to `audit/audit.log` using synchronous I/O.

## Outputs
- `PermissionDecision`: `Granted`, `Denied { reason }`, or `PendingConsent`.
- Durable log entry appended to `audit/audit.log`.

## Human Check
- Human operator acts as the runtime decision gate for all out-of-scope consent prompts.

## Warnings for Future Agents (What Failed & What NOT to Do)
1. **Never use native `async fn` inside `ConsentHandler`**: Rust 2021 RPITIT produces non-dyn-compatible traits (`E0038`). Retain `#[async_trait]` from the `async-trait` crate so `Arc<dyn ConsentHandler>` can be stored in the gate.
2. **Never expand scope by appending `/**` to individual files**: Appending `/**` to `/path/to/file.ext` generates `/path/to/file.ext/**`, which breaks glob matching for sibling files. When expanding from a file, always add both the exact path and its parent directory wildcard `<parent>/**`.
3. **Beware of `PolicyEngine::with_defaults()` keyword blocks**: Files containing words like `credential` are denied at layer 1 by default security policies before allowlist logic runs. Never use `credentials.json` for general permission tests; use `settings.json`.
4. **Synchronous durability is mandatory**: Never replace `std::fs` and `sync_data()` in `audit.rs` with buffered/async writers. Logs must survive unexpected harness crashes.
5. **Strict Workspace Isolation**: All file operations, reads, and tool runs must strictly stay within `/mnt/shareddata/projects/agentic harness`.
