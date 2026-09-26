# src/fs_permissions — FS Permission Gate Policy Enforcement

One job: Intercept filesystem calls and route them through one of two enforcement tiers — a General Consent Gate for ordinary out-of-scope access, and a Credential Gate for high-risk and explicitly-denied paths — then write synchronous audit records.

## Inputs
- Working (this run): Incoming target paths and operations (`Read`, `Write`, `Delete`, `CreateDir`).
- Reference (every run): `config/permissions.json` (baseline scope), `_shared/project-constraints.md`.

Do NOT load: Unrelated UI introspection, virtual input drivers, or external shell subprocess code.

## Submodules
- `mod.rs` — Main `FsPermissionGate` facade, tier dispatch, and the two gate flows.
- `allowlist.rs` — Glob evaluation, restricted-path scanning, session credential grants, and scope expansion.
- `consent.rs` — Async pause/resume operator consent bridge and the `SecretManager` / `PasswordVault` credential authority.
- `audit.rs` — Synchronous crash-safe audit logging to `audit/audit.log` via `std::fs` and `sync_data()`.

## Process

1. **Absolute Floor (absolute)**: two independent layers, neither relaxable by config or credential. (a) `rullama_permission::PolicyEngine::with_defaults()` — its `Deny` **and** `DenyWithMessage` verdicts are both final; (b) `allowlist::is_credential_material`, a non-configurable name-based predicate covering `*.key`, `*.pem`, `*.p12`, `id_rsa`, `.netrc`, `.env` and friends that the engine returns `Allow` for. Audited as `denied_by_policy`.
2. **Capability Kill-Switch (absolute)**: A globally disabled capability (`can_delete`, `can_create_dirs`) denies immediately. This is the only `AllowCheckResult::Denied` outcome and the only non-promptable one. Audited as `denied_capability_disabled`.
3. **Session Credential Grant**: If a valid credential already unlocked this exact path earlier in the session, grant immediately without re-prompting. Checked *before* the restricted scan, otherwise the grant would never take effect.
4. **Restricted-Path Scan**: Evaluate against `denied_paths` first, then `high_risk_paths`. A match routes to the **Credential Gate** (Tier 2) instead of the allow-list. `denied_paths` wins classification when a path matches both.
5. **Allowlist Check**: Evaluate against operation-specific allow patterns (`read_paths` or `write_paths`). If matched, grant immediately.
6. **Credential Gate (Tier 2)**: Prompt with `requires_password: true`, then validate the presented credential **synchronously inside the gate** against its own `SecretManager`. Success records a session-scoped, exact-path grant; failure audits `denied_high_risk_auth_failed`.
7. **General Consent Gate (Tier 1)**: For unrestricted out-of-scope paths, dispatch a `ConsentRequest` for a Yes/No. On approval, expand the session allow-list.
8. **Synchronous Audit**: Record every decision to `audit/audit.log` using synchronous I/O.

## Outputs
- `PermissionDecision`: `Granted`, `Denied { reason }`, or `PendingConsent`.
- Durable JSONL log entry appended to `audit/audit.log`, including the new `granted_credential_override` outcome for non-repudiation.

## Human Check
- Human operator acts as the runtime decision gate for all out-of-scope consent prompts and all Credential Gate challenges.

## Warnings for Future Agents (What Failed & What NOT to Do)
1. **Never use native `async fn` inside `ConsentHandler`**: Rust 2021 RPITIT produces non-dyn-compatible traits (`E0038`). Retain `#[async_trait]` from the `async-trait` crate so `Arc<dyn ConsentHandler>` can be stored in the gate.
2. **Never expand scope by appending `/**` to individual files**: Appending `/**` to `/path/to/file.ext` generates `/path/to/file.ext/**`, which breaks glob matching for sibling files. When expanding from a file, always add both the exact path and its parent directory wildcard `<parent>/**`. Only add a self-glob when the path is a real directory — see `scope_patterns_for` in `mod.rs`.
3. **Never match only `PolicyAction::Deny` at the floor**: the engine reports its "files containing 'secret' in the path" rule as `DenyWithMessage`, which is a denial too. Matching only `Deny` grants those paths with no prompt and a `granted_allowed` audit outcome. Match both variants.
4. **Never assume the engine's keyword list covers private keys**: measured against `rullama-permission` 0.12.0 it returns `Allow` for `*.key`, `*.pem`, `*.p12`, `.netrc`, and `id_rsa`. That gap is what `is_credential_material` exists to close. Measure the dependency's real behaviour; never infer a security property from its name.
5. **Keep each security property in exactly one place**: credential-material *files* are owned by the floor; sensitive *directories* (`**/.ssh/**`, `**/.aws/**`, `**/.gnupg/**`, `**/.kube/**`, `**/.docker/**`) are owned by `denied_paths`. Putting a pattern in both makes the config assert the opposite of the behaviour.
4. **Synchronous durability is mandatory**: Never replace `std::fs` and `sync_data()` in `audit.rs` with buffered/async writers. Logs must survive unexpected harness crashes.
5. **Strict Workspace Isolation**: All file operations, reads, and tool runs must strictly stay within `/mnt/shareddata/projects/agentic harness`.
9. **Never let a `denied_paths` match reach the General Consent Gate**: That flow widens scope via a parent-directory glob, which would silently release a deny without a credential. `handle_consent_flow` asserts this as defence in depth.
10. **Session credential grants must never be serialized**: They live in `AllowList::credential_grants`, deliberately outside `AllowListConfig`, so `config/permissions.json` stays a factory baseline. There is a unit test asserting this.
11. **A file-scoped credential grant must not unlock siblings**: Grants are exact-path by design. Widening them is a privilege-escalation bug, not a convenience.
12. **Never use `credential` or `secret` in a test path**: both are engine-denied before any harness logic runs. Use neutral names like `settings.json` or `archive.bin`. Note this also means the shipped `config/secrets/**` entries are shadowed by the floor.

