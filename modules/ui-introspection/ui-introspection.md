---
name: ui-introspection
description: The read-only perception pipeline and its two public operations, get_ui_tree and find_element.
status: implemented
consumes: [ui-backend]
produces: [ui-state-snapshot]
last-updated: 2026-11-03
---

# Module: ui-introspection

## Responsibility

Turn the host's accessibility tree into a **structured, id-addressed snapshot**
the controller can reason about, and answer targeted selector lookups without
materializing the whole tree. The module is the harness's perception layer and
is **read-only**: it contains no verb that clicks, types, sends a key, moves a
pointer, or otherwise mutates screen state (R1.3). Actions belong to `ui-action`
(which composes this facade with `virtual-input`), behind the permission gate and
the emergency stop.

The public surface is the `Introspector` facade:

```rust
pub fn get_ui_tree(&self, options: &ExtractOptions) -> Result<Arc<UITreeNode>, IntrospectionError>;
pub fn find_element(&self, query: &str, limit: usize, include_collapsed: bool, budget: TreeBudget)
    -> Result<FindResult, IntrospectionError>;
pub fn invalidate(&self) -> u64;
pub fn doctor(&self) -> DoctorReport;
```

`get_ui_tree` returns the whole desktop by default, or a re-rooted subtree when
`root_id` is set. `find_element` always walks (it must see the live tree) and
can be scoped to a subtree with `root_id`; it returns `{revision, coord, nodes, matched, report}`:
the matches plus their ancestor chain, with pruned containers' children hoisted.
A malformed selector is `InvalidQuery`, never an empty success (R5.1, D7).

## Exact Stack

| Concern | Choice | Version | Why |
|---|---|---|---|
| Language | Rust | 1.88+ | One implementation across backends; the workspace `rust-version`. |
| Serialization | `serde` / `serde_json` | 1.0 | Compact wire schema in [`docs/api/schema.md`](../../docs/api/schema.md). |
| Errors | `thiserror` | 1.0.x | Shared typed error vocabulary in `ui-introspection-error`. Pinned to the harness baseline. |
| Backend seam | `backend-trait` | workspace | Object-safe `UiBackend` + `BoxedBackend`; no FFI in this crate. |
| Fixture | `backend-fixture` | workspace | The only backend used by CI; deterministic headless tree. |
| Linux backend | `backend-linux` | workspace | AT-SPI2 **prototype**; does not yet implement `UiBackend`. |
| Walk | `tree-walker` | workspace | Bounded, cycle-safe, counted skips. |
| Arena | `node-arena` | workspace | Structural ids before pruning. |
| Normalization | `normalizer` + `ui-introspection-role` | workspace | Closed role vocabulary; unknown roles become `generic`, never dropped (R3.3). |
| Pruning | `tree-pruner` | workspace | Pure `should_keep` predicate; facade hoists children. |
| Queries | `query-engine` | workspace | CSS-like selector grammar. |
| Wire types | `harness-ipc` | workspace | Shared by the daemon and the MCP server. |
| MCP | `rmcp` | `=3.6.0` | Official Rust SDK; see `modules/ui-introspection/mcp.md`. |

Video: no new dependency for this module. `backend-linux` pins `atspi = 0.30.0`
because 0.x versions are breaking-change traps.

## Why this shape

- **One facade over small stages.** The pipeline is `walk → arena → normalize →
  address → prune → encode`. Each stage has its own crate and tests; the facade
  only orchestrates. No stage owns transport, a socket, or a CLI.
- **Addressing before pruning (R6.3).** Structural `NodeId`s are assigned on the
  normalized tree, then pruning hoists children. A pruned parent never changes
  a surviving node's id.
- **One bound on every walk (R4.1).** `TreeBudget` carries `max_nodes`,
  `max_depth`, `deadline`, and `max_off_screen`. A deadline hit is a **partial
  tree plus `truncated: true` and a non-null `cutoff`**, never a timeout error
  (R4.4). Skipped and collapsed nodes are counted in `WalkReport` (R5.2, R8.2).
- **Cache only the default snapshot.** The cache stores the whole-tree result.
  Scoped or filtered walks bypass it and must not poison it. `find_element`
  bumps the revision but does not write the cache, so a later cached
  `get_ui_tree` may return an older revision; revisions are monotonic and
  `invalidate` is the explicit refresh.
- **Read and act are different capabilities.** The facade has no action verbs,
  and `r1_3_the_public_surface_has_no_mutating_verbs` scans every `pub fn` in
  `src/` to keep it that way.

## File & Folder Layout

```
crates/
  ui-introspection/          ← the facade, types, addresser, encoder, cache,
                               query evaluation, doctor
    src/api.rs               ← Introspector, ExtractOptions, FindResult,
                               DoctorReport, get_ui_tree/find_element
    src/tree/                ← NodeId, WireNode, UITreeNode, WalkReport
    src/encode/              ← compact wire encoding
    tests/conformance/       ← one file per numbered requirement
  ui-introspection-role/     ← Role + UnknownRoleError leaf
  ui-introspection-error/    ← IntrospectionError leaf
  backend-trait/             ← UiBackend, NodeSnapshot, BoxedBackend
  backend-fixture/           ← demo_tree(), FixtureBackend
  backend-linux/             ← AT-SPI2 prototype only
  tree-walker/               ← BoundedWalker, TreeBudget, WalkStats
  node-arena/                ← arena and structural paths
  normalizer/                ← raw node → normalized node
  tree-pruner/               ← should_keep + hoisting
  query-engine/              ← selector parser and matcher
  harness-ipc/               ← UiRequest/UiResponse/WireError (shared)
```

## Setup Sequence

1. The workspace root already declares every crate and the shared dependency
   versions. Do not add a second `[workspace]`.
2. `cargo test --workspace` — includes the conformance suite under
   `crates/ui-introspection/tests/conformance/`.
3. The daemon selects a backend with `--ui-backend fixture|none` (default
   `fixture`). The fixture is the headless CI path; `none` disables the service
   with a typed `BackendUnavailable`.
4. A real Linux backend is follow-up work. It must implement `UiBackend` and
   keep blocking AT-SPI calls off the async reactor (the daemon already runs
   requests on `spawn_blocking`).
5. Run `doctor` first on any new platform: every check reports a prerequisite
   and its actual state.

## Connections

- **Consumes:** platform accessibility APIs through `backend-trait`; no
  permission-gate decision (reads are perception, not filesystem access).
- **Produces:** `ui-state-snapshot` — the `UITreeNode` / `FindResult` payload
  consumed by `ui-action` (candidates and co-ordinates), `mcp-host`, and the
  desktop UI.

## Excluded

- No action verbs: no click, type, key, pointer, drag, scroll, activate, or
  focus. Those are `ui-action` and `virtual-input`.
- No transport, socket, CLI, or process management. The daemon owns IPC
  (`src/ipc/`); the MCP server owns stdio (`crates/mcp/`).
- No OS-specific FFI in the core. Backends are the only place a platform API
  is touched.
- No cache authority in the MCP server. It is stateless and reconnects.

## Implementation Notes

- **Role cycle broken by a leaf.** `Role` lives in `ui-introspection-role` so
  the normalizer can depend on the vocabulary without depending on the core.
  `ui_introspection::Role` re-exports it.
- **Foreign errors.** `IntrospectionError` and `UnknownRoleError` live in leaf
  crates, so conversions from `AddressError`/`EncodeError` are `impl From` only
  where the target type is local; unknown-role mapping is the normalizer's
  `generic` fallback.
- **Root scoping.** `root_id` is resolved by a full bounded walk, then the
  scoped response re-roots at that node with local paths (`0…`). Scoped
  responses are not cached.
- **Fixture semantics.** `demo_tree()` contains a collapsed `Files` tree, an
  off-screen node, a disabled `Cancel`, and an unnamed pane — enough to exercise
  R7/R8/R12 without a display.
- **Status of the conformance map.** R1, R5, R6, R11, and R14 are wired. The
  remaining files are tracked in
  [`crates/ui-introspection/tests/conformance/CONTEXT.md`](../../crates/ui-introspection/tests/conformance/CONTEXT.md);
  targets are declared when written, never pre-declared empty.

## License

`LicenseRef-SACL-1.0` (source-available commercial), inherited from the
workspace. See [`LICENSE`](../../LICENSE),
[`THIRD_PARTY_LICENSES/`](../../THIRD_PARTY_LICENSES/README.md), and
[`_shared/project-constraints.md`](../../_shared/project-constraints.md) §
Licensing.
