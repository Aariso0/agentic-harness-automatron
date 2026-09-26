---
module: fs-permission-gate
status: implemented
consumes: []
produces: [permission-decision]
last-updated: 2026-09-26 (two-tier enforcement: General Consent Gate + Credential Gate)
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
- `src/fs_permissions/mod.rs` - Main permission coordinator and public API.
- `src/fs_permissions/allowlist.rs` - Logic for adding/removing/verifying paths against the allow-list.
- `src/fs_permissions/consent.rs` - The async flow for pausing execution and awaiting user approval via `request_access`, plus the `SecretManager` / `PasswordVault` credential authority used by the Credential Gate.
- `src/fs_permissions/audit.rs` - Logging system for all granted and denied access events.
- `config/permissions.json` - Persisted state of the current session's granted scopes.

> Note: the module id, the card filename, and the source folder are all `fs-permission-gate` / `fs_permissions`. The runtime config file keeps its historical name `config/permissions.json` for backwards compatibility with existing operator scripts.

# Setup Sequence
1. Add `rullama-permission` and `serde` (with `derive` features) to `Cargo.toml`.
2. Implement the `FsPermissionGate` struct to wrap the `rullama-permission` policy engine.
3. Create the `request_access` async bridge that communicates with the `session-lifecycle` UI for operator prompts.
4. Configure the default boot-up scope in `permissions.json`.

# Why this shape
The use of `rullama-permission` allows the harness to support complex, real-world filesystem rules (e.g., "Allow everything in `/project`, but deny `/project/.git`"). By implementing this as an application-level gate rather than a kernel sandbox, we can seamlessly pause the agent, prompt the human operator, and dynamically update the allow-list without restarting the process.

# Connections
- **Produces**: `permission-decision` (A boolean `granted`/`denied` or a `pending_consent` signal passed to the `file-command-exec` module).

# Policy Enforcement Tiers

The permission gate must support two distinct levels of access enforcement:

1.  **General Consent Gate (Default):** Used for standard operation and general out-of-scope path attempts. This relies on the async `consent.rs` flow, prompting the user with a simple Yes/No confirmation to dynamically expand the allow-list.
2.  **Credential Gate (High Risk):** Reserved exclusively for accessing designated high-risk directories (e.g., `/vault/*`, `config/secrets/*`). Access requires synchronous validation against a secret manager (or password vault) before consent is granted, ensuring non-repudiation and protecting sensitive assets.

*The system must check the requested path against configured High-Risk Prefixes first. If it matches, the Credential Gate logic bypasses general consent.*

**Implemented.** A Credential Gate challenge is password-only, not a Yes/No. `FsPermissionGate` holds its own `Arc<dyn SecretManager>` and validates the presented credential synchronously, so enforcement does not depend on which `ConsentHandler` is plugged in. A successful credential yields a session-scoped, exact-path grant. `denied_paths` matches are credential-gated on the same terms and are audited as `granted_credential_override`; see "Resolved: Can a Credential Override `denied_paths`?" below.

### Implemented Architecture
- `src/fs_permissions/mod.rs` coordinates the `FsPermissionGate` facade with `rullama_permission::PolicyEngine` and dispatches to the two enforcement tiers.
- `src/fs_permissions/allowlist.rs` wraps `FilesystemCapabilities` and `PathPattern`, and owns session-scoped credential grants.
- `src/fs_permissions/consent.rs` provides `ChannelConsentBridge`, `AutomatedConsentHandler`, the `SecretManager` trait, and the `PasswordVault` implementation.
- `src/fs_permissions/audit.rs` writes crash-resilient synchronous records to `audit/audit.log`.

### Tier Resolution Order
`FsPermissionGate::check_permission` evaluates in this order. The first two are absolute and can never be released.

| # | Step | Outcome | Overridable? |
|---|---|---|---|
| 1 | `rullama_permission::PolicyEngine` | `DeniedByPolicy` | No — absolute floor |
| 2 | Capability kill-switch (`can_delete`, `can_create_dirs`) | `DeniedCapabilityDisabled` | No — absolute floor |
| 3 | Session credential grant | `GrantedAllowed` | n/a (already authorized) |
| 4 | `denied_paths` scan | `HighRisk { overrode_deny: true }` | Yes — Credential Gate |
| 5 | `high_risk_paths` scan | `HighRisk { overrode_deny: false }` | Yes — Credential Gate |
| 6 | Allowlist match | `GrantedAllowed` | n/a |
| 7 | Otherwise | `OutOfScope` | Yes — General Consent Gate |

Step 3 precedes steps 4-5 deliberately: a grant is a cached authorization, so scanning restrictions first would make every session grant re-prompt forever.

### Credential Gate Semantics
- **Password only.** A Credential Gate challenge is not a Yes/No. The operator presents a credential; the gate validates it **synchronously against its own `Arc<dyn SecretManager>`**, not inside the handler, so enforcement holds for any `ConsentHandler` implementation.
- **Session-scoped, exact-path.** A successful grant covers only the exact file requested, or a directory and its subtree if a directory was requested. Sibling files stay locked. Grants live in `AllowList::credential_grants`, outside `AllowListConfig`, so they are never serialized into `config/permissions.json`.
- **Non-repudiation.** Releasing a `denied_paths` entry is audited as `granted_credential_override`, distinct from an ordinary consent grant.

### Configuration
| Key | Effect |
|---|---|
| `high_risk_paths` | Tier 2 prefixes, always credential-gated. |
| `denied_paths` | Credential-gated deny-override; released per-session by a valid credential. |
| `require_password_for_high_risk` | Master switch for `high_risk_paths` only. When `false`, high-risk paths fall back to the General Consent Gate. `denied_paths` matches **always** demand a credential regardless of this flag. |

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

6. **Scanning Restricted Paths Before Session Grants (FAILED)**:
   - *Attempt*: Running the `denied_paths` / `high_risk_paths` scan ahead of the session credential-grant check.
   - *Failure*: A path unlocked by a valid credential still matched its `denied_paths` pattern and was re-challenged on every access, so "session-scoped" grants never actually persisted.
   - *Rule*: Check `AllowList::credential_grants` BEFORE the restricted-path scan.

7. **A Defence-in-Depth Guard That Was Too Strict (FAILED)**:
   - *Attempt*: Blocking `handle_consent_flow` whenever `is_denied(path) || is_high_risk(path)`.
   - *Failure*: This also blocked the intentional `require_password_for_high_risk: false` downgrade, where a high-risk path is *supposed* to reach the general consent gate. Caught by `test_high_risk_master_switch_falls_back_to_general_consent`.
   - *Rule*: The guard must reject only `denied_paths` matches. High-risk paths are legitimately routable to general consent when the master switch is off.

8. **Using `.env` as a Deny-Override Test Path (FAILED)**:
   - *Attempt*: Testing credential override of `denied_paths` with `/workspace/.env`.
   - *Failure*: `.env` is blocked absolutely at the policy-engine layer, so the test asserted a grant that can never happen. The gate was right; the test was wrong.
   - *Rule*: When testing deny-override releases, pick a `denied_paths` entry the policy engine does not also block. Reserve `.env`, `*.key`, and `*.pem` for testing the engine floor.

### Resolved: Can a Credential Override `denied_paths`?
Previously an open question. **Decided: yes, for the session only.**

The operator can release a `denied_paths` entry by presenting a valid secret-manager credential. The grant is exact-path, lasts for the session, and is audited as `granted_credential_override` for non-repudiation. This is what `README.md` means by "the user can still allow specially denied permissions when needed by setting up a key/password".

Two floors were deliberately kept absolute after review:
- The `rullama_permission::PolicyEngine` layer. `.env`, `*.key`, and `*.pem` stay permanently unreachable.
- Disabled filesystem capabilities (`can_delete`, `can_create_dirs`).

**Known consequence:** under this policy a valid credential makes `/etc/**`, `/root/**`, `/boot/**`, `/sys/**`, and `/proc/**` reachable, since those are configured in `denied_paths`. If a stricter floor is wanted, the options are to move those entries out of `denied_paths` and into a new absolute list, or to give the `SecretManager` a notion of paths it refuses to unlock regardless of the credential.
