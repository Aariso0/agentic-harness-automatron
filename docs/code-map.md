# Code map

This page states what each source file is for, so the code does not have to.
It covers the files whose explanatory comments were removed when the project
adopted this documentation rule. Files not listed here either carry no
explanatory comments or still carry comments written by another author.

The contracts these files implement are in [`requirements.md`](requirements.md),
[`schema.md`](schema.md), and [`protocol.md`](protocol.md). Behaviour is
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
[`../modules/fs-permission-gate.md`](../modules/fs-permission-gate.md) and
[`../src/fs_permissions/CONTEXT.md`](../src/fs_permissions/CONTEXT.md).

---

## IPC transport (`src/ipc/`)

| File | Purpose |
|---|---|
| `src/ipc/mod.rs` | Transport module root and public socket API |
| `src/ipc/protocol.rs` | Request, response, and event envelope types |
| `src/ipc/dispatcher.rs` | Routes a decoded request to its handler |
| `src/ipc/ui.rs` | UI-facing methods: tree, find, invalidate, doctor |
| `src/ipc/writer.rs` | Serialized, ordered writes to a connected client |

The wire contract is [`protocol.md`](protocol.md).

---

## Memory store (`src/memory/`)

| File | Purpose |
|---|---|
| `src/memory/mod.rs` | Store handle and public recall/record API |
| `src/memory/record.rs` | Record and metadata types written to `memory/records.jsonl` |
| `src/memory/select.rs` | Deterministic candidate selection |
| `src/memory/screen.rs` | Write-side secret screen |
| `src/memory/budget.rs` | Token estimate and untrusted-recall delimiters |

The store contract is [`../memory/CONTEXT.md`](../memory/CONTEXT.md) and
[`../modules/long-term-memory.md`](../modules/long-term-memory.md).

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

Design: [D4](decisions/0004-synthesized-nodeid-structural-path-content-hash.md),
[D5](decisions/0005-id-graph-wire-format-not-nested-subtrees.md),
[D8](decisions/0008-revision-stamped-cache-50-ms-explicit-invalidation.md),
[D24](decisions/0024-encoder-emits-all-nodestate-keys.md).

### `crates/backend-trait`, `backend-fixture`, `backend-linux`

| File | Purpose |
|---|---|
| `crates/backend-trait/src/lib.rs` | Object-safe `UiBackend` seam and associated types |
| `crates/backend-fixture/src/backend.rs` | Deterministic fixture backend implementation |
| `crates/backend-fixture/src/node.rs` | Fixture node model |
| `crates/backend-linux/src/tree.rs` | AT-SPI2 prototype tree reader |

Design: [D2](decisions/0002-engine-agnostic-uibackend-trait.md),
[D10](decisions/0010-fixture-backend-is-mandatory-not-optional.md),
[D16](decisions/0016-platform-engines-get-their-own-crates-outside-the-core.md).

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

Design: [D7](decisions/0007-typed-errors-never-empty-results.md),
[D23](decisions/0023-introspectionerror-lives-in-a-shared-leaf-crate.md).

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

Design: [D22](decisions/0022-model-facing-mcp-server-uses-rmcp.md),
[D17](decisions/0017-the-harness-hosts-the-mcp-servers-a-separate-agent-process-reasons.md).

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
| `tests/release_automation.rs` | `release.toml` is well formed, the sync script stamps every manifest, the launcher resolves its `AppRun` symlink and seeds the data directory, and the release workflow stays wired to the metadata and gated on both CI workflows |

The test procedure is [`testing.md`](testing.md).

---

## Release tooling

| File | Purpose |
|---|---|
| `release.toml` | The release name and version source |
| `scripts/release-metadata.sh` | Prints `[release] name` or `[release] version` |
| `scripts/sync-version.sh` | Stamps the `release.toml` version into the Cargo manifests before a release build |
| `cmake/ReleaseMetadata.cmake` | Reads `release.toml` for the CMake builds |
| `packaging/Voice-AI` | Runtime wrapper that creates the data directory, seeds the policy, and starts the UI |
| `packaging/Voice-AI.launcher` | `/usr/bin/Voice-AI` entry point for deb and rpm |
| `packaging/nfpm.yaml` | deb and rpm layout and dependencies |
| `packaging/flatpak.yaml` | Flatpak manifest over the staged AppDir |
| `packaging/io.github.Aariso0.Automatron.desktop` | Desktop entry |
| `packaging/io.github.Aariso0.Automatron.svg` | Application icon |
| `.github/workflows/release.yml` | Runs the CI workflows, then builds and publishes the six unsigned Linux artifacts |

The release contract is [`release.md`](release.md).

---

## Manifests and build files

| File | Purpose |
|---|---|
| `Cargo.toml` | Workspace metadata, shared dependencies, workspace lints, root package |
| `crates/*/Cargo.toml` | Per-crate dependencies and lint inheritance |
| `CMakeLists.txt` | Root CMake wrapper; reads `release.toml` |
| `ui/CMakeLists.txt` | Qt 6 / C++20 UI build; reads `release.toml` |
| `ui/build.sh` | UI build helper |

The stack and versions are listed only in [`stack.md`](stack.md).
