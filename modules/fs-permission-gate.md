---
module: fs-permission-gate
status: implemented
consumes: []
produces: [permission-decision, consent-request]
last-updated: 2026-11-03 (consent v2: generic per-tool risk classes; filesystem contract unchanged and still implemented)
---

# What it does
Manages the agent's filesystem allow-list and intercepts calls to ensure they target in-scope paths; triggers the consent flow for out-of-scope access. It is also the **one policy point for every tool**, not just files: UI actions, shell, voice, clipboard, and third-party server calls ask this module for a decision and carry its answer into the audit trail.

# In Use
- [rullama-permission](https://docs.rs/crate/rullama-permission/latest) - Provides the core logic for glob-based allow-lists, deny-overrides, and capability management.
- [serde](https://serde.rs/) - Used for persisting the allow-list and session scope to disk as JSON.
- [tokio](https://tokio.rs/) - Manages the asynchronous pause/resume state when waiting for user consent.

### License audit
Checked 2026-09-27 against the crates.io registry API and the vendored `.crate` tarballs, not against memory. Project model: **source-available, commercial under SACL 1.0** (see `_shared/project-constraints.md` § Licensing).

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| rullama-permission 0.12.0 | `MIT OR Apache-2.0` | Allowed | Dual-licensed. Both `LICENSE-MIT` and `LICENSE-APACHE` ship in the tarball, so the project may elect MIT and drop every Apache notice duty. | None |
| serde 1.0 | `MIT OR Apache-2.0` | Allowed | Dual-licensed; elect MIT to avoid the NOTICE-carry-forward duty. | None |
| tokio 1.36+ | `MIT` | Allowed | MIT only, no dual election available and no Apache duties attached. | None |

> `rullama-permission` implements this project's absolute security floor, and its license is *electable*. Record the election explicitly so a future version bump that drops the MIT option surfaces as a licensing change instead of passing silently.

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
- `tests/fs_permission_gate_tests.rs` - Integration tests against the public API.
- `tests/module_card_conformance.rs` - Conformance suite. Every test maps to a numbered claim in this card, so code that contradicts the card fails the build.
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
- **Produces**: `permission-decision` (A boolean `granted`/`denied` or a `pending_consent` signal passed to the `file-command-exec` module) and `consent-request` (the generic, per-tool card broadcast to the UI; see Consent v2 below).
- **Second consumer**: `long-term-memory` also consumes `permission-decision` for every one of its five primitives, because its store is backed by ordinary files under `memory/**`. That module adds no new requirement to this gate — it is the same `Granted` / `Denied { reason }` / `PendingConsent` shape — but it makes two things load-bearing that were previously local to this card:
  - **The version pin.** `rullama-permission` must stay at **0.12.0**. The absolute floor's behaviour was measured against that version, and `is_credential_material` exists to close a gap in it. A version bump is now a cross-module security change, not a routine dependency update.
  - **Deny must not read as empty.** A consumer that treats `Denied` as "no data" cannot be told apart from "no data exists". The gate should keep `Denied { reason }` explicit and never collapse it into an empty success.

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
| 1 | Absolute floor: `rullama_permission::PolicyEngine` **+** `is_credential_material` | `DeniedByPolicy` | No — absolute floor |
| 2 | Capability kill-switch (`can_delete`, `can_create_dirs`) | `DeniedCapabilityDisabled` | No — absolute floor |
| 3 | Session credential grant | `GrantedAllowed` | n/a (already authorized) |
| 4 | `denied_paths` scan | `HighRisk { overrode_deny: true }` | Yes — Credential Gate |
| 5 | `high_risk_paths` scan | `HighRisk { overrode_deny: false }` | Yes — Credential Gate |
| 6 | Allowlist match | `GrantedAllowed` | n/a |
| 7 | Otherwise | `OutOfScope` | Yes — General Consent Gate |

Step 3 precedes steps 4-5 deliberately: a grant is a cached authorization, so scanning restrictions first would make every session grant re-prompt forever.

### The Absolute Floor (step 1, in detail)

Step 1 is **two independent layers**. Both are absolute, and no entry in `config/permissions.json` can widen or narrow either one.

**(a) `rullama_permission::PolicyEngine::with_defaults()`** — keyword rules. Ground truth, measured against `rullama-permission` 0.12.0:

| Path | Engine verdict |
|---|---|
| `.env`, `.env.local` | `Deny` |
| any path containing `credential` | `Deny` |
| any path containing `secret` | `DenyWithMessage` |
| `*.key`, `*.pem`, `*.p12`, `.netrc`, `id_rsa` | **`Allow`** |

Two consequences that are easy to get wrong:

- `DenyWithMessage` **is a denial**. Matching only `PolicyAction::Deny` silently bypasses the entire `secret` rule, granting those paths with no prompt and an `allowed` audit outcome. The gate matches both variants.
- The engine does **not** know about private-key material. `*.key` and `*.pem` reach it as `Allow`, which is why layer (b) exists.

**(b) `allowlist::is_credential_material`** — a non-configurable, file-name-based predicate in `allowlist.rs`. It closes the engine's private-key gap:

| Matches | Rule |
|---|---|
| `.env`, `.env.*` | mirrors the engine, so the floor cannot weaken if engine defaults change |
| `key`, `pem`, `p12`, `pfx`, `jks`, `keystore`, `ppk`, `asc`, `kdbx`, `ovpn` | final extension only, so `key` does not swallow `monkey.png` |
| `.netrc`, `_netrc`, `.npmrc`, `.pypirc`, `.pgpass`, `.htpasswd`, `.git-credentials`, `id_dsa`, `id_ecdsa`, `id_ed25519` | exact name |
| `id_rsa` + any suffix except `.pub` | private key with a rotated/orig extension |

Deliberately **not** matched, because they are publishable: `.pub`, `.crt`, `b.env`, and any name merely *containing* `key` (`keyboard.json`).

Handing an agent a private key would defeat the Credential Gate entirely, since that key is the very thing the gate exists to protect. This is also why `**/*.key` and `**/*.pem` were **removed** from `denied_paths` in `config/permissions.json`: the floor owns them absolutely, and leaving them in the deny list would falsely imply a credential could release them.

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

### Security Invariants

These must never change without a deliberate decision recorded in this card. Each is asserted by a named test in `tests/module_card_conformance.rs`.

| # | Invariant | Test |
|---|---|---|
| 1 | No credential, consent, or config entry releases a floor path. | `row1_engine_floor_is_absolute` |
| 2 | `DenyWithMessage` is treated as a denial, same as `Deny`. | `regression_deny_with_message_is_a_denial` |
| 3 | Public material (`.pub`, `.crt`, `keyboard.json`) stays reachable — the floor is not a blanket ban. | `row1_floor_does_not_block_public_material` |
| 4 | The floor predicate is name-based and total, with no config escape. | `floor_predicate_is_name_based_and_total` |
| 5 | A Credential Gate challenge cannot be satisfied by a bare Yes. | `semantics_password_only_no_yes_no_path` |
| 6 | A credential grant is exact-path; siblings stay locked. | `semantics_grant_is_exact_path_only` |
| 7 | Session grants are never serialized to `config/permissions.json`. | `semantics_grants_are_never_persisted` |
| 8 | A deny release is auditable as `granted_credential_override`, distinct from ordinary consent. | `semantics_non_repudiation_distinct_outcomes` |
| 9 | `require_password_for_high_risk: false` downgrades high-risk only, never a deny. | `config_master_switch_downgrades_high_risk_only`, `config_deny_override_ignores_master_switch` |
| 10 | A `denied_paths` match can never reach the General Consent Gate. | `note7_guard_allows_downgrade_but_blocks_deny_escape` |
| 11 | Scope expansion never emits the invalid file-as-directory glob. | `note2_scope_expansion_never_emits_file_glob` |
| 12 | A disabled capability is absolute even with a valid credential. | `row2_capability_kill_is_absolute` |
| 13 | An unanswered consent channel times out and denies. | `consent_bridge_times_out` |

### Conformance Testing

The claims in this card are **executable**. `tests/module_card_conformance.rs` walks the tier table, the floor, the credential-gate semantics, the configuration keys, and the shipped `config/permissions.json` itself — so a code change that contradicts the card fails `cargo test` rather than silently rotting the documentation.

```bash
# Full suite: 54 tests (17 unit + 13 integration + 24 card-conformance)
cargo test --offline

# Just the card-conformance suite
cargo test --offline --test module_card_conformance

# List the conformance tests, or run one by name
cargo test --offline --test module_card_conformance -- --list
cargo test --offline row1

# Watch the two-tier flow and the floor, case by case
cargo run --offline --bin fs-permission-gate-demo
```

Test conventions:
- All paths are **synthetic**. No test creates, reads, or depends on a real file outside the workspace.
- Audit sinks are written to `target/conformance-tests/<tag>/audit.log` — one directory per test, so the decisions behind any assertion can be read back. This is deliberate, to satisfy Build Note #4 (see the known gap below).
- A "the handler cannot answer" case is proved with `AutomatedConsentHandler::new(true, None)`: if the grant still succeeds, no prompt happened. This is how tier ordering is tested without a UI.

The demo binary exercises 11 cases end to end, covering both tiers and all three floor layers: `.env` (engine keyword), `server.key` (credential material), and `secret.json` (`DenyWithMessage`).

### What We Tried That Failed — Critical Warnings (DO NOT REPEAT)
1. **Native `async fn` in `ConsentHandler` Trait (FAILED)**:
   - *Attempt*: Defining `pub trait ConsentHandler { async fn request_consent(...) }` using Rust 2021 RPITIT.
   - *Failure*: Compiler error `E0038: trait is not dyn compatible` when storing as `Arc<dyn ConsentHandler>`.
   - *Rule*: ALWAYS use `#[async_trait]` from the `async-trait` crate for `ConsentHandler`. Do not revert to native async trait methods.

2. **Naive File Path Glob Expansion (FAILED)**:
   - *Attempt*: Expanding scope by naively appending `/**` to the target path: `format!("{}/**", path.display())`.
   - *Failure*: When `path` is a file (`/workspace/images/logo.png`), this produces `/workspace/images/logo.png/**`, which fails to match sibling files (`/workspace/images/other.png`) and generates invalid file globs.
   - *Rule*: Always add both the exact file path AND its parent directory glob (`<parent>/**`).

3. **Using "credentials" / "secret" Filenames in General Test Cases (FAILED)**:
   - *Attempt*: Testing password prompt flows using `config/credentials.json`.
   - *Failure*: `rullama_permission::PolicyEngine::with_defaults()` intercepts and unconditionally denies any file path containing "credential" at Policy layer 1, before the harness allowlist/consent logic is ever reached. The same applies to any path containing `secret`.
   - *Rule*: Do not use `credentials` or `secret` in any path for general allowlist/consent tests; use neutral names like `config/settings.json`. Note this also makes the shipped `config/permissions.json` entries `config/secrets/**` and `**/config/secrets/**` unreachable — they are shadowed by the engine floor and retained only as defence-in-depth.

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
   - *Failure*: `.env` is blocked absolutely at the floor, so the test asserted a grant that can never happen. The gate was right; the test was wrong.
   - *Rule*: When testing deny-override releases, pick a `denied_paths` entry the floor does not also block. Reserve `.env`, `*.key`, `*.pem`, `id_rsa`, and any path containing `credential`/`secret` for testing the floor.

9. **Matching Only `PolicyAction::Deny` (FAILED — security bypass)**:
   - *Attempt*: `if let PolicyAction::Deny = engine_decision.action { ... }` as the entire floor.
   - *Failure*: The engine reports its "files containing 'secret' in the path" rule as `DenyWithMessage`, not `Deny`. Matching only `Deny` let `/workspace/secret.json` through with **no prompt, no credential, and a `granted_allowed` audit outcome** — a silent, unaudited bypass of the floor.
   - *Rule**: Match both `PolicyAction::Deny` and `PolicyAction::DenyWithMessage(_)`. Regression test: `regression_deny_with_message_is_a_denial`.

10. **Assuming the Engine Blocks Private Keys (FAILED — false floor)**:
   - *Attempt*: Documenting `.env`, `*.key`, and `*.pem` as engine-blocked absolute paths.
   - *Failure**: Measured against `rullama-permission` 0.12.0, the engine returns `Allow` for `*.key`, `*.pem`, `*.p12`, `.netrc`, and `id_rsa`. Only `.env`/`credential`/`secret` are actually blocked. The documented floor was therefore much narrower than the real one, and `*.key` was reachable through ordinary general consent.
   - *Rule**: Never assume the engine's keyword list covers a security property. Add `is_credential_material` as an explicit, tested, non-configurable layer — and measure the engine's real behaviour instead of inferring it.

11. **Leaving Floor-Owned Patterns in `denied_paths` (FAILED — misleading config)**:
   - *Attempt**: Keeping `**/*.key` and `**/*.pem` in `denied_paths` alongside the new floor.
   - *Failure**: `denied_paths` means "credential-releasable deny". Listing a pattern the floor blocks absolutely states the opposite of what happens, and invites a future reader to "fix" the floor.
   - *Rule**: Each security property lives in exactly one place. Files are owned by the floor; sensitive *directories* (`**/.ssh/**`, `**/.aws/**`, `**/.gnupg/**`, `**/.kube/**`, `**/.docker/**`) are owned by `denied_paths` and stay credential-releasable.

### Resolved: Can a Credential Override `denied_paths`?
Previously an open question. **Decided: yes, for the session only.**

The operator can release a `denied_paths` entry by presenting a valid secret-manager credential. The grant is exact-path, lasts for the session, and is audited as `granted_credential_override` for non-repudiation. This is what `README.md` means by "the user can still allow specially denied permissions when needed by setting up a key/password".

Two floors were deliberately kept absolute after review:
- The absolute floor (`rullama_permission::PolicyEngine` + `is_credential_material`). `.env`, `*.key`, `*.pem`, `id_rsa`, and any path containing `credential` or `secret` stay permanently unreachable.
- Disabled filesystem capabilities (`can_delete`, `can_create_dirs`).

**Known consequence:** under this policy a valid credential makes `/etc/**`, `/root/**`, `/boot/**`, `/sys/**`, and `/proc/**` reachable, since those are configured in `denied_paths`. If a stricter floor is wanted, the options are to move those entries out of `denied_paths` and into a new absolute list, or to give the `SecretManager` a notion of paths it refuses to unlock regardless of the credential.

### Consent v2 — per-tool risk (designed, not built)

The filesystem tiers above are implemented and remain the authority for paths.
The product now exposes mutations that are not paths — a click on a node, a
shell argv, a spoken sentence, a third-party server call — so consent must be a
property of the **tool and its target**, not of a filesystem operation.

This section is a design addition. It does not change the implemented filesystem
behaviour, the absolute floor, or `rullama-permission` 0.12.0.

## Default policy

| Class | Examples | Default | Grantable |
|---|---|---|---|
| Read | `ui.get_ui_tree`, `fs.read_file`, `memory.recall`, `sys.stats`, `doctor`, `model.status` | Free, audited | n/a |
| UI mutation | `ui.act` (click, type, key, scroll) | Prompt with app, window, node name | Once / session (UI only) |
| Filesystem write | `fs.write_file`, `fs.delete` | Prompt with exact path and operation | Once / session (writes only) |
| Shell | `shell.run` | Prompt with the literal argv in a monospace block | Once / session (shell only) |
| Voice output | `voice.speak` | Prompt; a session grant is available after first use | Once / session |
| Credential | any floor or high-risk path | Credential Gate, password only | Session, exact path |
| Third-party mutation | any mutating tool from a sandboxed server | **Always** prompt, regardless of declared read-only | Once / session per server |

## Generic `ConsentRequest`

Additive fields; `path` and `operation` stay populated for filesystem tools so
the current consent card keeps working:

```jsonc
{
  "id": "req-42",
  "session": "agent",
  "server": "ui",              // first-party id or sandboxed server id
  "tool": "ui.act",
  "target": "firefox › Search — button",
  "args_summary": "click {node_id: \"0/3/7\"}",
  "risk": "mutation",          // read | mutation | shell | credential | third_party
  "provenance": "first_party", // first_party | third_party | remote
  "path": null,
  "operation": null,
  "reason": "agent wants to click Search",
  "tier": 1,
  "fingerprint": null          // third-party only
}
```

`ConsentResponse` keeps `{approved, scope_expansion, credential?}`. `scope` is
`once`, `session`, or `persistent`; the gateway only offers the scopes the
policy allows.

## Rules that do not bend

1. **Reads do not prompt; mutations do.** A read is still audited. A mutation
   without a decision is an `Internal` error, never an allow.
2. **Session grants are per capability.** "Allow UI actions for this session"
   does not grant writes, shell, or credentials.
3. **Shell never gets a persistent grant.** Once or session only, and the card
   shows the literal argv.
4. **Third-party mutations always prompt**, even if the server declares the tool
   read-only. The card shows the server id and its fingerprint.
5. **A persistent grant can never widen the absolute floor.** The floor is
   checked before consent is offered.
6. **A denial is `ConsentDenied`,** a typed error with the request id, never an
   empty success.
7. **Every consent decision is audited synchronously** — request id, tool,
   target, scope, and the UI client that answered.

## What the engine gains

- A per-tool **risk class** table, separate from the filesystem allow/deny
  lists. It is configuration, not an allow-list: a tool with no class is
  `mutation`.
- A `ConsentHandler` that can render the generic fields; the existing
  `ChannelConsentBridge` already broadcasts to every client, so the UI change is
  additive.
- `ConsentDenied` in the error vocabulary shared with `harness-ipc`.
- Persistence of persistent grants in `~/.config/automatron/consent.json`, keyed
  by `(server, tool, target_pattern, scope)`; session grants stay in memory and
  are never serialized.

# Open Items

Known, deliberate, and not yet resolved. Each is a decision waiting on the operator, not an oversight.

1. **`/etc` and `/root` are released by any valid credential.** The floor covers credential *material*, not sensitive *locations*. A correct operator password unlocks `/etc/hosts`. Two candidate hardenings: a separate absolute location list, or a `SecretManager` that refuses to unlock certain prefixes. **Undecided** — the current behaviour is the documented consequence of the `denied_paths` decision above.
2. **`config/secrets/**` and `**/config/secrets/**` in `config/permissions.json` are dead entries.** Any path containing `secret` is engine-denied before config is consulted, so these `high_risk_paths` entries can never fire. They are retained as defence-in-depth; `**/config/**` is the reachable guard for that directory. **Undecided** — prune or keep.
3. **`tests/fs_permission_gate_tests.rs` writes audit sinks to `std::env::temp_dir()`.** This violates Build Note #4 ("do not write outside the workspace") and predates it. The newer `tests/module_card_conformance.rs` uses `target/conformance-tests/` instead. **Unresolved** — the older file should be migrated for consistency.
4. **`README.md` §5 is aligned to the implementation, not to an earlier draft of the spec.** It now describes the real absolute floor. **Undecided** — confirm this is the intended reading of the spec, or revert §5 to spec-as-written.
