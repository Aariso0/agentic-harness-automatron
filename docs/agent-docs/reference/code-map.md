# Code map

This page states what each source file is for, so the code does not have to.
It covers the files whose explanatory comments were removed when the project
adopted this documentation rule. Files not listed here either carry no
explanatory comments or still carry comments written by another author.

The contracts these files implement are in [`requirements.md`](../../requirements.md),
[`schema.md`](../../api/schema.md), and [`protocol.md`](../../api/protocol.md). Behaviour is
verified by the tests listed at the end.

---

## Daemon root (`src/`)

| File | Purpose |
|---|---|
| `src/lib.rs` | Library entry point; re-exports the permission and memory modules |
| `src/main.rs` | Daemon binary; loads policy, installs logging, serves the socket |
| `src/fs_permissions/mod.rs` | Permission-gate entry point and decision types |
| `src/fs_permissions/allowlist.rs` | Path rules, credential-material predicate, saved allow-list |
| `src/fs_permissions/consent.rs` | Credential-gated override and session grants |
| `src/fs_permissions/audit.rs` | Synchronous append-only audit record writer |

The permission flow and its invariants are in
[`../modules/fs-permission-gate.md`](../../../modules/fs-permission-gate.md) and
[`../src/fs_permissions/CONTEXT.md`](../../../src/fs_permissions/CONTEXT.md).

---

## IPC transport (`src/ipc/`)

| File | Purpose |
|---|---|
| `src/ipc/mod.rs` | Transport module root and public socket API |
| `src/ipc/protocol.rs` | Request, response, and event envelope types |
| `src/ipc/dispatcher.rs` | Routes a decoded request to its handler |
| `src/ipc/ui.rs` | UI-facing methods: tree, find, invalidate, doctor |
| `src/ipc/writer.rs` | Serialized, ordered writes to a connected client |

The wire contract is [`protocol.md`](../../api/protocol.md).

---

## Memory store (`src/memory/`)

| File | Purpose |
|---|---|
| `src/memory/mod.rs` | Store handle and public recall/record API |
| `src/memory/record.rs` | Record and metadata types written to `memory/records.jsonl` |
| `src/memory/select.rs` | Deterministic candidate selection |
| `src/memory/screen.rs` | Write-side secret screen |
| `src/memory/budget.rs` | Token estimate and untrusted-recall delimiters |

The store contract is [`../memory/CONTEXT.md`](../../../memory/CONTEXT.md) and
[`../modules/long-term-memory.md`](../../../modules/long-term-memory.md).

---

## Workspace crates

### `crates/ui-introspection`

| File | Purpose |
|---|---|
| `src/lib.rs` | Facade exports and crate-level wiring |
| `src/api.rs` | Public `get_ui_tree` and `find_element` entry points |
| `src/cache.rs` | Revision-stamped tree cache with explicit invalidation |
| `src/encode.rs` | Wire-schema encoder for `UITreeNode` |
| `src/error.rs` | Core error conversions around the shared error leaf |
| `src/normalize/mod.rs` | Normalisation stage entry point |
| `src/normalize/role.rs` | Role normalisation against the shared vocabulary |
| `src/tree/mod.rs` | Tree stage entry point |
| `src/tree/node.rs` | Internal tree node and state model |
| `src/tree/address.rs` | Structural `NodeId` construction |
| `src/tree/coords.rs` | Coordinate and bounds handling |

Design: [D4](../../adr/0004-synthesized-nodeid-structural-path-content-hash.md),
[D5](../../adr/0005-id-graph-wire-format-not-nested-subtrees.md),
[D8](../../adr/0008-revision-stamped-cache-50-ms-explicit-invalidation.md),
[D24](../../adr/0024-encoder-emits-all-nodestate-keys.md).

### `crates/backend-trait`, `backend-fixture`, `backend-linux`

| File | Purpose |
|---|---|
| `crates/backend-trait/src/lib.rs` | Object-safe `UiBackend` seam and associated types |
| `crates/backend-fixture/src/backend.rs` | Deterministic fixture backend implementation |
| `crates/backend-fixture/src/node.rs` | Fixture node model |
| `crates/backend-linux/src/tree.rs` | AT-SPI2 prototype tree reader |

Design: [D2](../../adr/0002-engine-agnostic-uibackend-trait.md),
[D10](../../adr/0010-fixture-backend-is-mandatory-not-optional.md),
[D16](../../adr/0016-platform-engines-get-their-own-crates-outside-the-core.md).

### Pipeline stage crates

| File | Purpose |
|---|---|
| `crates/tree-walker/src/lib.rs` | Bounded, cycle-safe traversal |
| `crates/tree-walker/src/budget.rs` | Node and depth budget accounting |
| `crates/node-arena/src/arena.rs` | Flat arena for walked nodes |
| `crates/node-arena/src/node.rs` | Arena node record |
| `crates/node-arena/src/lib.rs` | Arena crate exports |
| `crates/normalizer/src/lib.rs` | Normalizer crate exports |
| `crates/normalizer/src/normalizer.rs` | OS role to shared-role mapping |
| `crates/normalizer/src/tables/linux.rs` | Linux role table |
| `crates/normalizer/src/tables/macos.rs` | macOS role table |
| `crates/normalizer/src/tables/windows.rs` | Windows role table |
| `crates/tree-pruner/src/lib.rs` | Noise-reduction predicates |
| `crates/query-engine/src/lib.rs` | Selector parser and matcher |

### Shared vocabulary and errors

| File | Purpose |
|---|---|
| `crates/ui-introspection-role/src/lib.rs` | Shared role vocabulary |
| `crates/ui-introspection-error/src/lib.rs` | Shared typed error enum |

Design: [D7](../../adr/0007-typed-errors-never-empty-results.md),
[D23](../../adr/0023-introspectionerror-lives-in-a-shared-leaf-crate.md).

### Transport and MCP

| File | Purpose |
|---|---|
| `crates/harness-ipc/src/lib.rs` | Shared request, response, event, and tool-event payloads |
| `crates/mcp/src/lib.rs` | MCP server implementation over `rmcp` |
| `crates/mcp/src/main.rs` | MCP stdio binary |
| `crates/mcp-host/src/lib.rs` | Gateway crate root and host handle |
| `crates/mcp-host/src/registry.rs` | Server registry |
| `crates/mcp-host/src/handle.rs` | Server handle types and lifecycle |
| `crates/mcp-host/src/policy.rs` | Tool allow-list policy |
| `crates/mcp-host/src/gateway.rs` | Aggregated socket server |

Design: [D22](../../adr/0022-model-facing-mcp-server-uses-rmcp.md),
[D17](../../adr/0017-the-harness-hosts-the-mcp-servers-a-separate-agent-process-reasons.md).

---

## Desktop UI (`crates/desktop-ui`)

The crate is its own workspace; see
[D39](../../adr/0039-the-desktop-ui-is-its-own-cargo-workspace.md). Its contracts
are in [`desktop-ui.md`](../../features/desktop-ui.md).

| File | Purpose |
|---|---|
| `Cargo.toml`, `Cargo.lock` | Crate manifest and its own dependency lock |
| `build.rs` | `tauri-build` entry point |
| `tauri.conf.json` | Window, webview assets, CSP, bundle targets and payload |
| `capabilities/default.json` | Webview capability set |
| `icons/*.png` | Bundle icons derived from the red brand logo |
| `src/lib.rs` | Module re-exports |
| `src/main.rs` | CLI parsing, endpoint resolution, single instance, hotkey, Tauri builder, window events |
| `src/status.rs` | Daemon state to `VisualState` and `Tone`, including the offline and unknown fallbacks |
| `src/protocol.rs` | Harness event decoding, consent payloads, `UiCommand` line encoding |
| `src/endpoint.rs` | Candidate order, resolution, data directory, seed, spawn spec |
| `src/client.rs` | Background Unix socket client, reconnect backoff, `ClientEvent` stream |
| `src/daemon.rs` | Runtime directory preparation and process spawn |
| `src/consent.rs` | Consent queue, password gating, response construction |
| `src/lifecycle.rs` | Lifecycle commands, visibility transitions, tray enablement |
| `src/brand.rs` | Brand PNG decode, background removal, crop, square resize, tint, tooltip |
| `src/tray.rs` | Tray icon, menu, and state-driven enablement |
| `src/app_state.rs` | Shared model, event fan-out, Tauri commands, external-link opener |
| `src/llm.rs` | Provider table, keyring bridge, request builders, reply parsing, redaction |
| `src/web.rs` | Embedded assets and webview payload types |
| `web/index.html` | Sessions sidebar, main conversation header, bottom composer, settings pane, and resize-handle markup |
| `web/styles.css` | Dark Claude-style sidebar/main layout, ambient tint, motion, type, bottom composer, resize handles, Markdown and history layout |
| `web/render.js` | Pure renderer model, sessions reducer, local session/history persistence and migration, Markdown parser, status view, key actions |
| `web/render.test.mjs` | Node tests for the renderer model, sessions, history, Markdown, window config, and layout |
| `web/app.js` | Tauri IPC wiring, DOM rendering, Markdown DOM builder, resize handles, consent interactions |
| `web/fonts/Inter-Variable.woff2` | Inter variable font with its SIL OFL license |
| `scripts/test.sh` | Rust, Node, format, clippy, and tree check |
| `scripts/check-tree.sh` | Rejects retired UI references and source files |
| `scripts/capture.sh` | Manual palette screenshot |
| `scripts/states.sh` | Boots the renderer in headless Chrome and checks the four visual states |
| `scripts/states.mjs` | Chrome DevTools Protocol driver for the state capture |
| `scripts/states_check.py` | Asserts tone, label, painted dot pixel, and page height per state |

---

## Tests

| File | Proves |
|---|---|
| `crates/backend-fixture/tests/integration_test.rs` | Fixture backend returns the documented tree |
| `crates/node-arena/tests/integration_test.rs` | Arena storage and lookup |
| `crates/normalizer/tests/integration_test.rs` | Role tables map to the shared vocabulary |
| `crates/query-engine/tests/integration_test.rs` | Selector parsing and matching |
| `crates/tree-pruner/tests/integration_test.rs` | Noise predicates remove the right nodes |
| `crates/tree-walker/tests/integration_test.rs` | Traversal bounds and cycle safety |
| `crates/ui-introspection/tests/conformance/r01_public_surface.rs` | R1: read-only public surface |
| `crates/ui-introspection/tests/conformance/r05_failure_semantics.rs` | R5: typed errors, never empty results |
| `crates/ui-introspection/tests/conformance/r06_addressing.rs` | R6: structural `NodeId` |
| `crates/ui-introspection/tests/conformance/r11_caching.rs` | R11: revision-stamped cache |
| `crates/ui-introspection/tests/conformance/r14_serialization.rs` | R14: wire schema and all `NodeState` keys |
| `crates/mcp-host/tests/gateway_conformance.rs` | Gateway routing, policy, and lifecycle |
| `tests/fs_permission_gate_tests.rs` | Gate decisions, overrides, and audit records |
| `tests/mcp_e2e.rs` | Real `rmcp` client through the daemon socket |
| `tests/module_card_conformance.rs` | Module cards agree with the code |
| `crates/desktop-ui/tests/client_round_trip.rs` | Socket connect, event decoding, chunk order, disconnect |
| `crates/desktop-ui/tests/endpoint_spawn.rs` | Public endpoint, seed, and spawn-spec contracts |
| `crates/desktop-ui/src/*` unit tests | Status mapping, protocol, consent, lifecycle, brand icons, tray rules, provider requests and replies, keyring round trip (ignored by default) |
| `crates/desktop-ui/web/render.test.mjs` | Answer accumulation, activity cap and order, consent cards, key actions, chat state transitions, sessions and migration, history persistence, Markdown parsing, resize window config, sidebar/composer layout |
| `tests/release_automation.rs` | `release.toml` is well formed, the sync script stamps every manifest, Tauri bundles carry the sibling binaries, the release workflow stays wired to the metadata and gated on both CI workflows, and the retired UI paths stay gone |

The test procedure is [`testing.md`](../../development/testing.md).

---

## Release tooling

| File | Purpose |
|---|---|
| `release.toml` | The release name and version source |
| `scripts/release-metadata.sh` | Prints `[release] name` or `[release] version` |
| `scripts/sync-version.sh` | Stamps the `release.toml` version into the Cargo manifests before a release build |
| `crates/desktop-ui/tauri.conf.json` | Tauri bundle targets and the files mapped into deb, rpm, and AppImage |
| `.github/workflows/release.yml` | Runs the CI workflows, then builds the root binaries, the Tauri bundles, and the archives |

The release contract is [`release.md`](../../operations/release.md).

---

## Manifests and build files

| File | Purpose |
|---|---|
| `Cargo.toml` | Workspace metadata, shared dependencies, workspace lints, root package, UI exclusion |
| `crates/*/Cargo.toml` | Per-crate dependencies and lint inheritance |
| `crates/desktop-ui/Cargo.toml` | Standalone Tauri workspace manifest |
| `.github/workflows/rust.yml` | Root workspace test and advisory lint |
| `.github/workflows/desktop-ui.yml` | Desktop UI system dependencies, Rust tests, renderer tests, lint, and tree check |

The stack and versions are listed only in [`technology-stack.md`](../../architecture/technology-stack.md).
