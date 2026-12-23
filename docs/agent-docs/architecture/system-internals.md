# System Internals

Detailed implementation map for the Agentic Desktop Automation Harness.
Source code, tests, and manifests override this document on disagreement.

---

## Process boundaries

| Process | Binary | Owns | Never does |
|---|---|---|---|
| Daemon | `automatron-harness` (`src/main.rs`, root package `fs-permission-gate`) | Permission gate, audit writer, UI introspection cache and revision counter, IPC server, MCP host gateway, long-term memory store | Call a model |
| MCP adapter | `automatron-mcp` (`crates/mcp`) | stdio MCP JSON-RPC surface to external clients | Open a backend, cache a tree, mint a revision, spawn the daemon |
| Desktop UI | `automatron-ui` (`crates/desktop-ui`, separate Cargo workspace) | Palette, tray, endpoint resolution and daemon spawn, consent prompts, provider settings/chat call | Store the provider key in the harness or logs |

`automatron-agent` is designed but not built. Until it exists, the desktop UI
holds the provider keyring entry and makes the provider call.

---

## Workspace and crate ownership

The root Cargo workspace has `members = ["crates/*"]` and excludes
`crates/desktop-ui`.

| Area | Path | Responsibility |
|---|---|---|
| Permission gate and daemon | `src/fs_permissions/` | `FsPermissionGate`, allow-list and credential-material floor, consent handlers, synchronous audit writer |
| Daemon IPC | `src/ipc/` | Request/response envelope, dispatcher, UI-facing methods, ordered connection writer |
| Memory store | `src/memory/` | Record store, deterministic selection, secret screening, token-bounded briefings |
| Perception facade | `crates/ui-introspection` | `get_ui_tree` and `find_element`, tree cache, encoder, error mapping |
| Shared leaves | `crates/ui-introspection-role`, `crates/ui-introspection-error` | Unified role vocabulary and typed error enum |
| Backend seam | `crates/backend-trait` | Object-safe `UiBackend` trait |
| Backends | `crates/backend-fixture`, `crates/backend-linux` | Deterministic fixture backend; AT-SPI2 diagnostic prototype (not yet a `UiBackend`) |
| Pipeline stages | `crates/tree-walker`, `crates/node-arena`, `crates/normalizer`, `crates/tree-pruner`, `crates/query-engine` | Bounded traversal, node arena, role normalization, noise pruning, selector matching |
| Wire payloads | `crates/harness-ipc` | Shared request, response, event, and v2 gateway payloads |
| MCP | `crates/mcp`, `crates/mcp-host` | stdio adapter and in-process aggregated gateway with registry and allow-list policy |
| Desktop UI | `crates/desktop-ui` | Tauri palette and tray; webview is plain HTML/CSS/ES modules |
| Scripts | `scripts/` | `release-metadata.sh`, `sync-version.sh`, third-party licence generator |
| Permission baseline | `config/permissions.json` | Default allowed, high-risk, and denied paths |

---

## Data ownership and invariants

- **One policy point:** `src/fs_permissions/mod.rs` is the only permission gate.
  `denied_paths` override allowed paths and are credential-gated for the session;
  the absolute floor (`rullama_permission::PolicyEngine` plus
  `is_credential_material`) and a disabled filesystem capability cannot be
  released.
- **One audit writer:** `src/fs_permissions/audit.rs` appends synchronously to
  `audit/audit.log`. Denials are typed errors, never empty results.
- **One cache and revision counter:** the daemon owns the UI tree cache and
  revision; clients decode snapshots and never mint revisions.
- **One tool registry/gateway:** `crates/mcp-host` aggregates first-party
  servers in process. The filesystem permission gate is not yet mounted behind
  the gateway policy hook.
- **Stored memory is data, not authority:** `src/memory/` filters, screens, and
  truncates records; it never scores or infers. Any path named in a record is
  re-checked by the permission gate when acted upon.
- **Provider key boundary:** keys live in the OS keyring via the desktop UI's
  `keyring` bridge and are never logged, audited, or passed to sandboxed
  servers.

---

## Execution paths

### Permission decision

1. A caller requests a path operation through `FsPermissionGate`.
2. The credential-material predicate and policy engine absolute floor run first.
3. `denied_paths` and high-risk prefixes route through the credential gate.
4. Out-of-scope ordinary paths trigger general consent or return
   `PendingConsent`.
5. Every decision is persisted synchronously to `audit/audit.log` as a typed
   `AuditRecord`.
6. Allowed paths inside the configured scope proceed; refusals return typed
   `Denied` errors.

### Daemon socket and MCP

1. `src/main.rs` loads policy, constructs the permission gate and vault, starts
   the UI IPC server, and mounts the in-process MCP host.
2. Clients connect to the Unix socket (or named pipe). Frames are
   newline-delimited JSON defined by `src/ipc/protocol.rs` and the
   `crates/harness-ipc` payloads.
3. `src/ipc/dispatcher.rs` routes decoded requests to UI methods or gateway
   methods; `src/ipc/writer.rs` serializes ordered responses per connection.
4. `crates/mcp` translates stdio MCP JSON-RPC into daemon requests and maps
   typed daemon errors back to MCP tool results. Logs go to `stderr` only.

### UI introspection

1. `crates/ui-introspection/src/api.rs` serves `get_ui_tree` and
   `find_element`.
2. The walker traverses the backend within node/depth/deadline budgets; a cut
   returns a partial tree with `truncated` and `cutoff_reason`.
3. Nodes are normalized to the shared role vocabulary, assigned addresses
   before pruning, and pruned of noise.
4. The encoder emits the compact id-graph JSON pinned by the R14 conformance
   test.
5. The cache stores revision-stamped snapshots; `invalidate` advances the
   revision and clears the cache.

### Desktop UI

1. `crates/desktop-ui/src/main.rs` resolves the endpoint, enforces single
   instance, registers the hotkey, and starts the Tauri webview and tray.
2. `endpoint.rs` resolves or spawns a sibling `automatron-harness`; `client.rs`
   maintains the socket connection and emits `ClientEvent` values.
3. `protocol.rs` decodes daemon events and encodes UI commands; `consent.rs`
   queues consent prompts and validates responses.
4. `llm.rs` reads/writes provider settings through the keyring and performs
   provider HTTP calls; `web/render.js` is the pure renderer model tested by
   Node.

---

## Testing surfaces

- Root workspace: `cargo test --workspace --all-targets --locked`
- Desktop UI: `sh crates/desktop-ui/scripts/test.sh`
- Conformance suites: `crates/ui-introspection/tests/conformance/` and
  `tests/module_card_conformance.rs`
- End-to-end protocol: `tests/mcp_e2e.rs` and daemon socket tests
- Release and governance: `tests/release_automation.rs`,
  `tests/repository_governance.rs`

See [`../reference/code-map.md`](../reference/code-map.md) for the file-by-file
map and [`../../development/testing.md`](../../development/testing.md) for
the procedure.
