---
module: permission-gate
status: implemented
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

# Build Notes for Future Agents

### Implemented Architecture
- `src/permissions/mod.rs` coordinates the `PermissionGate` facade with `rullama_permission::PolicyEngine`.
- `src/permissions/allowlist.rs` wraps `FilesystemCapabilities` and `PathPattern`.
- `src/permissions/consent.rs` provides `ChannelConsentBridge` and `AutomatedConsentHandler`.
- `src/permissions/audit.rs` writes crash-resilient synchronous records to `audit/audit.log`.

### What We Tried That Failed — Critical Warnings (DO NOT REPEAT)
1. **Native `async fn` in `ConsentHandler` Trait (FAILED)**:
   - *Attempt*: Defining `pub trait ConsentHandler { async fn request_consent(...) }` using Rust 2021 RPITIT.
   - *Failure*: Compiler error `E0038: trait is not dyn compatible` when storing as `Arc<dyn ConsentHandler>`.
   - *Rule*: ALWAYS use `#[async_trait]` from the `async-trait` crate for `ConsentHandler`. Do not revert to native async trait methods.

2. **Naive File Path Glob Expansion (FAILED)**:
   - *Attempt*: Expanding scope by naively appending `/**` to the target path: `format!("{}/**", path.display())`.
   - *Failure*: When `path` is a file (`/workspace/images/logo.png`), this produces `/workspace/images/logo.png/**`, which fails to match sibling files (`/workspace/images/other.png`) and generates invalid file globs.
   - *Rule*: Always add both the exact file path AND its parent directory glob (`<parent>/**`).

3. **Using "credentials" Filenames in General Test Cases (FAILED)**:
   - *Attempt*: Testing password prompt flows using `config/credentials.json`.
   - *Failure*: `rullama_permission::PolicyEngine::with_defaults()` intercepts and unconditionally denies any file path containing "credential" at Policy layer 1, before the harness allowlist/consent logic is ever reached.
   - *Rule*: Do not use `credentials` in filenames for general allowlist/consent tests; use neutral names like `config/settings.json`.

4. **Directory Isolation**:
   - *Rule*: Do NOT attempt to read, write, or probe files outside `/mnt/shareddata/projects/agentic harness` (e.g., `~/.cargo/registry/` or `/tmp/`). All inspection must remain workspace-local.

5. **Durable Synchronous I/O Requirement**:
   - *Rule*: `audit.rs` must continue to use `std::fs` with synchronous `file.sync_data()`. Do NOT replace with buffered or async tokio file writers, as crash durability is a non-negotiable project constraint.
