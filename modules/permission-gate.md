---
module: permission-gate
status: drafted
consumes: []
produces: [permission-decision]
last-updated: 2026-09-26
---

# What it does
Manages the agent's filesystem allow-list and intercept calls to ensure they target in-scope paths; triggers the consent flow for out-of-scope access.

# In Use
- [rullama-permission](https://docs.rs/crate/rullama-permission/latest) - Provides the core logic for glob-based allow-lists, deny-overrides, and capability management.
- [serde](https://serde.rs/) - Used for persisting the allow-list and session scope to disk as JSON.
- [tokio](https://tokio.rs/) - Manages the asynchronous pause/resume state when waiting for user consent.

# Excluded
- [motosan-sandbox](https://github.com/motosan-dev/motosan-sandbox) - Rejected because the spec requires a "semi-automatic" consent flow (prompting the user), whereas hard kernel-level sandboxing typically fails silently or crashes the process without a built-in "ask for permission" bridge.
- [capsec](https://docs.rs/capsec/latest/capsec/index.html) - Rejected as it provides compile-time safety, but the harness needs runtime flexibility to expand scope based on user input.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| Policy Engine | rullama-permission | 0.12.0 | Native support for globs, deny-overrides, and AI-agent capability patterns. |
| Serialization | serde | 1.0 | Industry standard for persisting the allow-list between sessions. |
| Logic Layer | Rust | 1.80+ | Matches the `session-lifecycle` runtime for zero-overhead integration. |

# File & Folder Layout
- `src/permissions/mod.rs` - Main permission coordinator and public API.
- `src/permissions/allowlist.rs` - Logic for adding/removing/verifying paths against the allow-list.
- `src/permissions/consent.rs` - The async flow for pausing execution and awaiting user approval via `request_access`.
- `src/permissions/audit.rs` - Logging system for all granted and denied access events.
- `config/permissions.json` - Persisted state of the current session's granted scopes.

# Setup Sequence
1. Add `rullama-permission` and `serde` (with `derive` features) to `Cargo.toml`.
2. Implement the `PermissionGate` struct to wrap the `rullama-permission` policy engine.
3. Create the `request_access` async bridge that communicates with the `session-lifecycle` UI for operator prompts.
4. Configure the default boot-up scope in `permissions.json`.

# Why this shape
The use of `rullama-permission` allows the harness to support complex, real-world filesystem rules (e.g., "Allow everything in `/project`, but deny `/project/.git`"). By implementing this as an application-level gate rather than a kernel sandbox, we can seamlessly pause the agent, prompt the human operator, and dynamically update the allow-list without restarting the process.

# Connections
- **Produces**: `permission-decision` (A boolean `granted`/`denied` or a `pending_consent` signal passed to the `file-command-exec` module).

# Open Questions
- Should the user be able to set a "password" for high-risk directories (as mentioned in the README) or just a simple Yes/No prompt? (Assuming Yes/No for now, but adding a hook in `consent.rs` for potential password verification).

# Build Notes for the Implementing Agent
- Ensure that `denied_paths` always take precedence over `allowed_paths` to prevent accidental exposure of sensitive system files.
- The `audit.rs` module must write logs synchronously to disk (using `std::fs` instead of async) to ensure that crash-induced logs are not lost in a buffer.
