# Project Constraints

These global decisions apply to all modules in the Agentic Desktop Automation Harness.

## Technical Must-Haves
- **Low Latency**: The harness is in the perception-action hot path. Minimize round trips and payload sizes.
- **Stability**: Interfaces must be stable contracts; underlying OS dependencies (UI-tree, HID) are treated as black boxes.
- **Auditability**: All out-of-scope filesystem access must be synchronously logged to `audit/audit.log` (`fsync` / `sync_data()`).
- **Deny Precedence**: `denied_paths` override any allowed path. A match is credential-gated rather than absolute — the Credential Gate can release it for the session with a valid secret-manager credential, and the release is audited as `granted_credential_override`. Two floors remain absolute and are not credential-releasable: the **absolute floor** (the `rullama_permission::PolicyEngine` keyword rules plus the non-configurable `is_credential_material` predicate in `src/fs_permissions/allowlist.rs`, covering `.env`, `*.key`, `*.pem`, `id_rsa`, and any path containing `credential` or `secret`) and a disabled filesystem capability.
- **One Owner Per Security Property**: a pattern must not appear in both the absolute floor and `denied_paths`. The floor states "never reachable"; `denied_paths` states "credential-releasable". Listing a pattern in both makes the config assert the opposite of the behaviour. Credential-material *files* belong to the floor; sensitive *directories* (`**/.ssh/**`, `**/.aws/**`, `**/.gnupg/**`, `**/.kube/**`, `**/.docker/**`) belong to `denied_paths`.

## Forbidden
- **No Logic in Harness**: The harness does not plan or reason; it only executes and gates.
- **No Sudo/Destructive Commands**: `execute_command` must block `sudo`, `rm -rf`, etc.
- **No Blind Execution**: The harness must only function when the UI elements are on screen (fail-safe).
- **No Access Outside Workspace**: Agents and harness modules must not inspect or touch directories outside the project root (`/mnt/shareddata/projects/agentic harness`).
- **No Async/Buffered Audit Logging**: Audit writes cannot use buffered or asynchronous background writers that could drop events on crashes.
