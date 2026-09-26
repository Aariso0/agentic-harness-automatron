# config — Factory Permission Profiles and Baseline Scopes

One job: Store factory reference configurations, default allowlists, denied overrides, and high-risk policies that govern agent access boundaries across sessions.

## Role
- **Factory** (stable baseline configurations; read on boot, updated only when human operator permanently expands scope or reconfigures policies).

## Inputs
- Baseline policy settings defined by developer/operator.
- Schema definitions from `modules/fs-permission-gate.md`.

Do NOT load: Runtime audit logs or ephemeral session consent tokens.

## Files
- `permissions.json` — Persisted baseline scope containing `read_paths`, `write_paths`, `denied_paths`, `high_risk_paths`, and `require_password_for_high_risk`.

## Process
1. On harness startup, `FsPermissionGate` reads `config/permissions.json`.
2. Validates JSON structure against `AllowListConfig`.
3. Compiles glob patterns via `rullama_permission::PathPattern`.
4. Enforces precedence: `denied_paths` are classified ahead of `high_risk_paths`, and both ahead of `read_paths` / `write_paths`.
5. Both lists route to the Credential Gate. A match is **not** an absolute block — a valid secret-manager credential releases it for the session, exact-path only.

## Outputs
- In-memory `AllowList` compiled structures passed into `FsPermissionGate`.
- Runtime session credential grants are deliberately **not** written back here; they live only in `AllowList::credential_grants` for the lifetime of the process. Only an operator selecting `ScopeExpansion::Persistent` in the General Consent Gate rewrites this file.

## Human Check
- Verify that critical system directories (`/etc/**`, `/root/**`, `/boot/**`, `/sys/**`, `/proc/**`), VCS internals (`**/.git/**`), and credential stores (`**/.ssh/**`, `**/.aws/**`, `**/.gnupg/**`, `**/.kube/**`, `**/.docker/**`) remain in `denied_paths`. These are credential-releasable for the session; see the "Known consequence" note in `modules/fs-permission-gate.md`.- Do **not** add credential-material file patterns here. `.env`, `*.key`, `*.pem`, `*.p12`, `id_rsa`, `.netrc` and friends are owned absolutely by the non-configurable floor in `src/fs_permissions/allowlist.rs` (`is_credential_material`) plus the `rullama_permission::PolicyEngine` keyword rules. Adding them to `denied_paths` would falsely imply a credential can release them, and no config entry can relax the floor.
- Remember that any path containing `credential` or `secret` is engine-denied before this file is consulted. The entries `config/secrets/**` and `**/config/secrets/**` are therefore currently shadowed and act as defence-in-depth only; `**/config/**` is the reachable guard for that directory.
- Ensure changes here are intentional and audited before deployment.
- `memory/**` appears in both `read_paths` and `write_paths` because the long-term memory store (`modules/long-term-memory.md`) is a **Product** artifact that the agent must be able to read and write without a per-call consent prompt. It follows the same rule as `audit/**`: Product artifacts are agent-writable, Factory configuration is not. `config/**` itself is deliberately absent from `write_paths`, so the agent cannot rewrite its own policy. Do not "tidy" `memory/**` out of `write_paths` — doing so makes every `remember()` fall out of scope and defeats the semi-automatic model.
- Do **not** relocate the store under `config/`. `**/config/**` is in `high_risk_paths`, which would make every memory operation credential-gated.
