---
name: finalizer
description: Wires every pipeline module into the two public entry points, and specifies the move of this repo into the harness. The last module built.
status: implemented
last-updated: 2026-10-23
---

# Module: finalizer

> **Status: executed (2026-10-23).** The finalizer and the move landed in
> `/mnt/shareddata/projects/agentic harness`; the source repo was dissolved.
> See `modules/ui-introspection/ui-introspection.md`, `modules/ui-introspection/mcp.md`, and the harness
> `PLAN.md`. The text below is kept as the handoff record and the reasoning,
> not as outstanding work.

> **Read this first if you are an agent picking this up.**
>
> This card is a **handoff spec**, not just an architecture note. Two jobs:
>
> 1. **The finalizer** — the module that wires the finished pipeline stages
>    into the two public operations (`get_ui_tree`, `find_element`).
> 2. **The move** — this repo is being dissolved into the Agentic Desktop
>    Automation Harness repo (`/mnt/shareddata/projects/agentic harness`).
>    This card is the plan for that too, because the two are the same work:
>    you cannot wire the stages without deciding where the crates live.
>
> **Do not build the finalizer *here*.** Build it in the harness repo, where
> the code ends up. This repo becomes a read-only archive.
>
> **The finalizer is built LAST.** Every stage it needs now has code. Its job
> is to be the thing that finally makes the pieces touch.

---

## Phase 0 — Read this first

Four things, in this order. A decision record beats a module card; code beats
both.

1. **This repo's `chat/CURRENT.md`** — the verified state, the module table
   with real code paths, and **"The four gaps that define the finalizer's
   real job."**
2. **This repo's `chat/journal/22-10-2026.md`** — what was pulled, what was
   measured, and the eight findings (read the code; do not trust the cards).
3. **This repo's `chat/decisions/20261022-122710-opencode-the-harness-absorbs-this-repo-s-code-the-ui-intr.md`**
   — the harness absorbs this repo's code; the harness's `xa11y` plan is
   superseded; the move is a **dissolve**, not a vendor or a submodule.
4. **The harness repo's own `chat/`** — it has its own to-do queue and its own
   decisions. Work in both queues.

**Precedence, highest first:** the user's instruction → the harness repo's
verified code → this repo's decision records → this repo's module cards →
this repo's chat notes.

**This card was rewritten on 2026-10-22.** The previous version described a
13-row seam inventory written *before* `tree-walker`, `node-arena`,
`normalizer`, `tree-pruner` and `query-engine` had code, and it assumed those
stages lived inside the core crate. **They do not — they are separate
crates.** If you are reading an older copy of this card, throw it away.

---

## Responsibility

Compose the pipeline stages into the **two public operations** the crate
promises — `get_ui_tree` and `find_element` — close every seam between the
modules that were left open by building them in isolation, and land the whole
thing inside the harness repo so the model can actually call it.

- **Owns:** the public API surface (R1.1, R1.2), the orchestration order, the
  `UiNode` → `TreeNode` bridge, the walk bound, the query grammar, the
  platform backend selection, the MCP tool surface, and the file layout in
  the harness repo.
- **Does not own:** any rule that belongs to a stage. If you find yourself
  writing a *pruning* rule, an *addressing* rule, or a *role-mapping* rule
  inside the finalizer, stop — it belongs in that stage's module, where it can
  be tested headlessly.

---

## The current reality (verified 2026-10-22, `f64dba0`)

`cargo test --workspace` → **56 passed, 0 failed**.
`cargo clippy --workspace --all-targets` → **0 errors** (warnings are
test-only `unwrap`/`expect`/`panic`).

### What exists, and where

| Stage | Crate | Public surface you will bind to |
|---|---|---|
| Backend trait | `crates/backend-trait` | `trait UiNode { id()->String; role()->String; name()->Option<String> }`, `trait UiBackend { type Node: UiNode; get_node(&str)->Result<Node,NodeError>; get_root()->Result<Node,NodeError>; get_child_ids(&str)->Result<Vec<String>,NodeError> }`, `NodeError` → `IntrospectionError` |
| Fixture backend | `crates/backend-fixture` | In-memory `UiBackend` — **use this for headless tests** |
| Tree walker | `crates/tree-walker` | `DfsWalker<'a, B: UiBackend>: Iterator<Item = B::Node>`, `DfsWalker::new(&backend, start_id: String)` |
| Tree pruner | `crates/tree-pruner` | `TreePruner<I>: Iterator<Item = N>` where `N: UiNode` |
| Query engine | `crates/query-engine` | `enum Query { IdEquals(String), RoleEquals(String), NameContains(String), And(Box<Query>,Box<Query>), Or(..) }`, `Query::matches<N: UiNode>(&self, &N) -> bool` |
| Node arena | `crates/node-arena` | `NodeArena<T>` (`alloc`, `alloc_anonymous`, `add_child`, `get_by_key`, `ancestors`, `dfs_preorder`, `map`), `ArenaNode<T>`, `RawNode {id,role,name,bounds:Option<[f64;4]>,enabled,focused,checked,selected,expanded}` |
| Normalizer | `crates/normalizer` | `Normalizer::normalize_role(&str, Platform) -> Role`, `normalize_role_detailed`, `normalize_raw_node(&RawNode, Platform) -> NormalizedNode`, `normalize_arena(&NodeArena<RawNode>, Platform) -> NodeArena<NormalizedNode>`, `Platform::{Linux,MacOs,Windows}` |
| Core types | `crates/ui-introspection` | `tree::{TreeNode, WireNode, UITreeNode, NodeId, NodeState, Rect, CoordSpace, WalkReport, Addresser}`, `normalize::Role`, `encode::{encode_tree, to_json}`, `cache::TreeCache`, `error::IntrospectionError` |
| Error leaf | `crates/ui-introspection-error` | `IntrospectionError` (9 variants) + `code()` + `retryable()` |

`Addresser::assign_ids_to_tree(&mut TreeNode)` assigns ids **before**
pruning (R6.1). `encode_tree(&TreeNode, revision, coord, report) -> Result<UITreeNode, EncodeError>`
produces the wire payload (R14). `TreeCache::get_or_try_fetch(fetch)` /
`invalidate()` / `revision()` handle caching and the revision counter (R11).

### The four gaps — this is the finalizer's real job

**1. `TreeBudget` does not exist.**
`grep -rn TreeBudget crates/` returns nothing. R4.1 ("every walk carries a
bound") has no type. `DfsWalker` has no `max_nodes`, no `max_depth`, no
deadline, no off-screen cut — it is unbounded. The card you are reading used
to carry a `DEFAULT_BUDGET` constant; **there is nothing to bind it to.**
You must **decide** the bound and implement it: max nodes, max depth, a
deadline, and an off-screen policy. The deadline's semantics are fixed by
R4.4 — hitting it returns the **partial tree plus a `WalkReport` with
`truncated: true`**, never `IntrospectionError::Timeout`. `Timeout` is a
*backend call* deadline (protocol §6), a different fact.

**2. There is no query parser.**
`query-engine` is an AST plus a matcher. Nothing turns a query **string**
into a `Query`. R5.1's "a malformed query returns `InvalidQuery`, never
`Ok(vec![])`" has **no producer today**. You must define the grammar and
parse it. The harness README §6 already promises `find_element(query)` by
"role, text, id, or region" — the grammar must cover that. A syntax error
must be `IntrospectionError::InvalidQuery { span, near }`, not an empty
result.

**3. Two type universes, unbridged.**
- The **core crate** speaks `TreeNode` / `WireNode` / `UITreeNode` /
  `NodeId` / `NodeState` / `Rect` / `Role` (an enum).
- The **new crates** speak `backend_trait::UiNode` (id/role/name as plain
  `String`) and `node_arena::RawNode` / `normalizer::NormalizedNode` (role as
  `Role`, bounds as `[f64; 4]`, **not** `Rect`).

`DfsWalker` and `TreePruner` yield `UiNode`. `Addresser` and `encode_tree`
consume `TreeNode`. **Nothing converts between them.** That conversion is the
finalizer's central job and it was missing from the original seam list.
Two ways to close it — pick one deliberately:
- **(a) Convert at the seam.** Normalize `UiNode` → `RawNode` → `NormalizedNode`
  → `TreeNode` as the walk proceeds. Keeps the core's types authoritative.
- **(b) Make `TreeNode` implement `UiNode`.** Then the walker and pruner can
  consume it directly. Requires `UiNode::role()` to return `String`, so
  `TreeNode` would need a string role accessor alongside the enum one —
  check that this does not create two sources of truth for a role.

**4. The walker swallows backend failures.**
`DfsWalker::next` uses `if let Ok(node) = ...` and `if let Ok(children) = ...`.
A stale node is silently skipped and the traversal just ends. That is the
`.ok()` pattern D7 forbids. A skipped node must become a **counted**
`WalkReport` entry, never a silent omission.

### Also true (do not get these wrong)

- `TreePruner` **flattens**; it does not subtree-prune. A dropped "panel" keeps
  its children, because the DFS iterator yields them independently. Do not
  read "semantic reduction" as subtree removal.
- The module card is `modules/ui-introspection/pruner.md`; the crate is `crates/tree-pruner`.
- `tree-walker`, `query-engine` and `tree-pruner` are workspace **members**
  but are **absent** from `[workspace.dependencies]`, and they do not inherit
  `[workspace.package]` or `[lints] workspace = true` — they pin
  `version`/`edition` locally. Fix this as you move them.
- `ui-introspection-server` and `ui-introspection-cli` still `exit(1)`.
- `backend-linux` is a **prototype**: an AT-SPI2 dump tool, not a
  `UiBackend` impl, unbounded, errors swallowed with `.ok()`. It is not a
  usable backend yet. The headless path is `backend-fixture`.
- `backend-win` and `backend-macos` do not exist.

---

## The target layout in the harness repo

**The end state: no folder named `ui-introspection-module` anywhere in the
harness repo.** Everything is dissolved into the harness's own structure.

The harness repo (`/mnt/shareddata/projects/agentic harness`) currently has:
`AGENTS.md`/`CLAUDE.md`, `CONTEXT.md`, `PLAN.md`, `_index/`, `_shared/`,
`_templates/`, `modules/`, `config/`, `audit/`, `memory/`, `chat/`,
`src/{fs_permissions,ipc,memory}/`, `tests/`, and a **single-package**
`Cargo.toml` named `fs-permission-gate` with a `[[bin]] automatron-harness`.

### Decide the crate home first — it blocks everything else

**DECIDED 2026-10-22: Option (A) — convert the harness root into a Cargo
workspace.** Rationale is in the harness's `chat/decisions/`; the short
version: the MCP server (§ "The transport is new work") needs to be its own
binary, the daemon needs to depend on the ui-introspection crates, and the
harness's module table implies `session-lifecycle`, `virtual-input` and
`file-command-exec` become real crates too. A single package cannot hold
three binaries and a crate tree cleanly; a workspace can, and it is the
shape the product is heading in anyway.

| Option | Shape | Cost |
|---|---|---|
| **(A) Convert the harness root into a Cargo workspace** ✅ **CHOSEN** | `crates/` as members; the existing `fs-permission-gate` package becomes a member | Touches the harness's build for everything; `[[bin]]` moves; CI workflow (`.github/workflows/rust.yml`) may need path fixes |
| **(B) Path dependency under `src/`** | `src/ui_introspection/` as a path dep of the existing single package | Keeps the harness's build intact; but the harness's package then depends on the ui-introspection crates, and the `[[bin]]` grows a dependency it does not need — and there is nowhere clean to put a second binary |

**If you are the next agent and you disagree with (A)**, write the
disagreement into the harness's `chat/decisions/` with the reason, and follow
it everywhere. But note the constraint that settles it: **the MCP server is a
separate binary**, and a separate binary with its own dependency set is
awkward inside a single package that also contains the daemon.

Target workspace shape:

```
Cargo.toml                       ← [workspace] members = [...]
crates/
  fs-permission-gate/            ← the existing package, now a member
  ui-introspection/              ← core: types, addresser, encoder, cache
  ui-introspection-error/        ← shared error leaf
  backend-trait/  backend-fixture/  backend-linux/  (+ win/macos later)
  tree-walker/  node-arena/  normalizer/  tree-pruner/  query-engine/
  mcp/                           ← NEW: the `automatron-mcp` binary
```

`Cargo.lock` must be committed — CI runs `cargo test --all-targets --locked`.

### Where things go

| From this repo | To the harness repo | Note |
|---|---|---|
| `crates/ui-introspection-error/` | `crates/ui-introspection-error/` (or the `src/` equivalent of your chosen shape) | Leaf crate; stays a leaf |
| `crates/ui-introspection/` | `crates/ui-introspection/` | The core: types, addresser, encoder, cache, error re-exports |
| `crates/backend-trait/` | `crates/backend-trait/` | The OS seam |
| `crates/backend-fixture/` | `crates/backend-fixture/` | Headless CI backend — keep it, it is the only way to test without a display |
| `crates/backend-linux/` | `crates/backend-linux/` | Prototype; mark it as such in its `CONTEXT.md` |
| `crates/tree-walker/`, `crates/tree-pruner/`, `crates/query-engine/`, `crates/node-arena/`, `crates/normalizer/` | same names | Rename only if the harness has a naming rule that forces it |
| `crates/ui-introspection-server/` | **do not carry it over** | The harness already has `src/ipc/`. Reconcile, do not duplicate |
| `crates/ui-introspection-cli/` | `crates/ui-introspection-cli/` **or** a `doctor` subcommand on the harness binary | The harness has no CLI crate today |
| `docs/requirements.md` | `modules/ui-introspection/ui-introspection.md` + `docs/` in the harness | Merge; do not duplicate |
| `docs/protocol.md`, `docs/schema.md` | harness `docs/` | **These are the wire contract the harness README already promises.** They are the most valuable thing in this repo — do not lose them |
| `docs/decisions.md` (D1–D14), `docs/engine-gate.md` | harness `modules/ui-introspection/ui-introspection.md` §Decisions, or the harness `docs/` | D1 (read-only), D7 (typed error), D9 (no I/O) are **binding** on the harness module |
| `modules/*.md` (15 cards) | the harness's `modules/` — **merge with the existing `modules/ui-introspection/ui-introspection.md`**, do not overwrite it | The existing card says "use xa11y"; that row is superseded |
| `docs/dependencies.md` (licence audit) | harness `_shared/` or the module card's licence section | The harness is closed-source commercial and allows **only permissive licences** |
| `tests/conformance/` | the harness's `tests/` | R5/R6/R11/R14 suites are the harness's proof |
| `chat/` | **split**: harness-specific notes go into the harness's `chat/`; this repo's history stays here | The harness's `chat/` is the live one after the move |

### The one thing that must not be lost

`docs/protocol.md` and `docs/schema.md` define the **exact wire format** the
harness README §Tool interface already advertises
(`get_ui_tree(root_id?) -> UITreeNode`, `find_element(query) -> UITreeNode[]`).
They are generated-from-source in principle (R14.4) but there is **no
`gen-schema` binary yet** — `docs/schema.md` is hand-maintained today, and
the R14 conformance test is what guards it against drift. Carry both files
and the test, and do not let the schema drift during the move.

---

## The tool surface the model calls

The harness README §Tool interface (lines 193–194) already names the two
tools. They must land as **real, callable** tools — that is the point of the
exercise, and it is the thing the user will check.

| Tool | Params | Returns | Wire source |
|---|---|---|---|
| `get_ui_tree` | `root_id?: string`, `include_collapsed?: bool` (default `false`, R8.2) | `UITreeNode` — `{revision, root, coord, nodes[], report}` | `docs/protocol.md` §4 `get_ui_tree` |
| `find_element` | `query: string` (required), `limit?: number` (default `50`) | `UITreeNode[]` — the matching nodes | `docs/protocol.md` §4 `find_element` |
| `invalidate` | — | `{revision: u64}` | `docs/protocol.md` §4 `invalidate` |
| `doctor` | — | platform prerequisite report | `docs/protocol.md` §4 `doctor` |

### Rules the tool surface inherits

- **Read-only.** No tool may change screen state (D1). `get_ui_tree` and
  `find_element` are perception; action lives in `virtual-input`. A tool
  named `click` in this module is a bug.
- **A typed error is never an empty result** (D7). "Extraction failed" and
  "there is nothing there" must be distinguishable. The wire error shape is
  `{code, message, retryable, detail}` assembled by the transport from
  `IntrospectionError::code()` and `.retryable()` — the error crate
  deliberately carries **no serde**, so the transport owns serialization.
- **Truncation is never silent.** A partial tree says so, in `WalkReport`.
- **The revision is the staleness contract** (R11.1/R11.2). A caller holding
  `tree.revision` compares it against the current revision to detect that an
  action changed the screen. `invalidate` is called by the input layer after
  every action — that is the caller's contract, not the facade's.
- **`find_element` must not materialize a full tree** (R1.2) — it is the
  cheap path and the model should use it ~90% of the time.
- **Cache key is the request.** A scoped walk (`root_id`) and a whole-tree
  walk are **different snapshots**. If the cache keys on nothing, key it, or
  hold one cache per option-set. A scoped walk must never poison a
  whole-tree read (R6.4).

### The transport is new work — and it is NOT a ui-introspection component

The harness's `src/ipc/` is a **Qt-UI protocol** (`UiMessage` / `HarnessMessage`
over a Unix socket or a named pipe). It is **not MCP**. The MCP server that
exposes `get_ui_tree` / `find_element` to the model does not exist and must be
built.

> **The MCP server is a HARNESS-level component, not part of this module.**
> It is the model's view of the whole harness, and it will eventually expose
> all four capability groups (README §4.1 file/command, §4.2 UI introspection,
> §4.3 virtual input, §4.4 memory). The four tools below are only the first
> batch. Build the server so that adding the next batch is a matter of adding
> a tool entry, not a redesign.

#### The decision (2026-10-22 — see the harness's `chat/decisions/`)

**`rmcp` — the official Rust MCP SDK, Tier 1. Built in the harness repo at
move time, as a new binary `automatron-mcp`, speaking MCP over stdio.**

*Evidence for the choice (verified 2026-10-22):*

- **Tier 1 official.** `modelcontextprotocol.io/docs/sdk` lists the Rust SDK
  in **Tier 1** — the same maintenance-commitment tier as Python, TypeScript,
  Go and C#.
- **Actively maintained.** v3.6.0 published 2026-10-20, two days before the
  decision. 38.7M crates.io downloads; the next Rust MCP crate
  (`rust-mcp-sdk`) has 318K — `rmcp` is ~120× ahead.
- **Same toolchain as the daemon.** Rust + C++/Qt6 product. No new runtime:
  no Python interpreter to pin, package and support on every platform. (The
  Python SDK has the biggest community — 24.6k stars, `fastmcp` 28.2k — but
  it makes Python a runtime dependency of a shipped desktop product.)
- **Schema generation is built in.** The `server` feature bundles `schemars`,
  and `#[tool_router]` / `#[tool]` derive the `inputSchema` from the same
  struct that deserializes the arguments. One source of truth, zero drift.
- **The error model matches D7.** `ErrorData { code, message, data }`,
  `CallToolResult::is_error` and `structured_content` map directly onto "a
  typed error is never an empty result" — the model sees `isError` plus
  structured detail.
- **No HTTP/TLS bloat by default.** `default = ["base64", "macros", "server"]`
  and `server = ["transport-async-rw", "schemars", "dep:pastey", "uuid"]`. No
  `reqwest`, no `hyper`, no TLS stack unless opted in (`reqwest` and `hyper`
  are optional deps reachable only from `auth`, `server-side-http` and the
  streamable-HTTP transports). **Verified against the crates.io API for
  3.6.0**: the unconditional dependency set is `chrono, futures, indexmap,
  libc, pin-project-lite, serde, serde_json, thiserror ^2, tokio ^1,
  tokio-util ^0.7, tracing ^0.1`; adding `transport-io` (stdio) also turns on
  `tokio/io-std`, `tokio/io-util` and `tokio/net`. The macro path adds
  `rmcp-macros` and `pastey`.

*Licence:* the official MCP project is **relicensing MIT → Apache-2.0** — every
official SDK's LICENSE file opens with the transition notice. So the harness's
MIT preference no longer discriminates between official SDKs. Apache-2.0
**allows selling closed-source software**; the obligations are to ship the
NOTICE contents, state modifications, and not use the "MCP" trademark. That
goes in `_shared/NOTICE.md` and costs nothing else.

*Caveats the next agent must handle:*

- **Pin exactly.** `rmcp` has published **69 versions in 19 months** (0.1 →
  3.6.0) with breaking type renames. Use `rmcp = "=3.6.0"` and read the
  changelog before every bump. This is the harness's standing rule —
  *"Security-Critical Versions Are Pinned, Not Merely Current"* — applied to
  a fast-moving framework.
- **Two `thiserror` majors will coexist.** `rmcp` wants `thiserror = "2"`;
  the harness pins `thiserror = "1.0.x"`. Cargo allows both side by side, so
  nothing is force-upgraded — but two copies are in the tree, and the
  harness's "measured, not updated" rule wants that recorded.
- **The spec moved to `2026-07-28` (SEP-2106).** `outputSchema` may now be any
  JSON Schema type (not just `object`), and `structuredContent` may be any
  JSON value. Read this before pinning the wire contract in
  `docs/protocol.md`.

#### The dependency to add

```toml
# workspace Cargo.toml
# `transport-io` = stdio (tokio/io-std) — the MCP stdio transport.
# `server`  = the server role + schemars + pastey + uuid.
# `macros`  = #[tool_router] / #[tool] (also in `default`, listed for clarity).
# default features stay ON; do NOT set default-features = false.
rmcp = { version = "=3.6.0", features = ["server", "macros", "transport-io"] }
```

`transport-io` is the feature that actually buys you stdio
(`transport-io = ["transport-async-rw", "tokio/io-std", "tokio/net"]` —
**verified against the crates.io features API for 3.6.0**). Without it you
have the server role but no stdin/stdout transport.

`schemars` comes along with the `server` feature — do not add it separately
unless you need it outside the tool macros.

**Do not derive the schema from the internal API types.** The model-facing
parameters are a *narrower projection* than the internal facade: the model
must not choose the tree budget (the harness owns that — README §"No Logic in
Harness", and the "Low Latency" constraint). Define a dedicated per-tool
params struct (`GetUiTreeParams { root_id: Option<String>, include_collapsed:
Option<bool> }`) and derive from *that*.

#### The architecture — the MCP server is a CLIENT of the daemon

```
AI agent (opencode / Claude Desktop / Cursor)
    │  spawn · stdio · newline-delimited JSON-RPC 2.0
    ▼
automatron-mcp          ← NEW binary. Stateless translator. No cache, no
    │                       revision counter, no tree logic, no permission logic.
    │  connect · harness IPC socket · newline-delimited JSON (same shape)
    ▼
automatron-harness      ← the EXISTING daemon. Owns: the tree cache, the
    │                       revision counter, the audit log, the permission gate,
    │                       the session lifecycle.
    ▼
ui-introspection crate → AT-SPI2 / UIA / AX
```

**The MCP server must NOT open its own accessibility backend.** Three reasons,
all of them the harness's own rules:

1. **R11 breaks.** `tree.revision` is the staleness contract: the controller
   holds a revision, acts, re-reads, and compares. `invalidate` is called by
   the **input layer**, and virtual-input lives in the daemon. A server with
   its own backend runs its own `TreeCache` with its own counter — the
   comparison would span two processes' counters.
2. **The audit trail splits.** `audit/audit.log` has exactly one synchronous
   writer ("No Async/Buffered Audit Logging"). A second process writing to it
   is a corruption risk and a split trail.
3. **One owner per property.** Cache, revision counter, audit writer,
   permission gate, session lifecycle — each has one owner. A side-channel
   server with its own backend is a second owner of all five, and reaches
   around the harness boundary the README draws ("the harness treats them as
   black boxes and only guarantees the shape of what it re-exposes upstream").

**Consequences the next agent must handle:**

- `src/ipc/mod.rs` today accepts **one** client (`max_instances(1)`, a single
  `accept()`, then `serve_client`). Serving both the Qt UI and the MCP server
  means the listener must **loop and serve connections concurrently**.
- The IPC protocol is mostly fire-and-forget `UiMessage` → `HarnessMessage`
  broadcasts. A request/response shape **with ids** is needed for a tool call
  that must await a result — including one that blocks on operator consent
  (`execute_command` against an out-of-scope path routes through the gate and
  the Qt UI consent dialog; the MCP call must await that round-trip).
- The MCP server must **never write to stdout except JSON-RPC**. Logs go to
  stderr. A stray `println!` corrupts the stream.
- If the daemon is not running, `tools/call` must return a **typed, actionable
  error** naming `cargo run --bin automatron-harness` — not hang, and not spawn the daemon
  (session lifecycle has one owner).
- **Scope the read-only test correctly.** The MCP server *will* expose
  mutating tools (`click`, `type_text`) once virtual-input lands. The
  read-only assertion belongs to the **ui-introspection module's** public
  surface, not to the whole MCP server.

#### Requirements for the transport

- It must be startable in a test, and its tool list must be inspectable
  without a model.
- The tool schemas must be generated from the same types the facade uses, or
  they will drift from `docs/protocol.md` on the first change.
- It must surface the typed error as `isError` + the wire error body, so the
  model can tell "no match" from "extraction failed".
- It must not become a second home for tree logic (D9, and the harness's
  own `modules/ui-introspection/ui-introspection.md` says the same about the server).
- It must not become a second home for **permission** logic: the file/command
  tools route through the daemon's gate, never through the MCP server.

#### When to reconsider

Reconsider `rmcp` (or add a Streamable-HTTP transport) when the product needs
MCP features beyond tools — resources, prompts, sampling, elicitation — or
remote access to a running harness over HTTP. Both need the same module
boundary to be in place first, which is why the boundary comes before the
framework.

---

## The seam inventory (rewritten 2026-10-22)

Each row is independently testable. Land it, run the suite, move on. **Do not
land them all in one commit.**

| # | Seam | State at `f64dba0` | What must happen |
|---|---|---|---|
| 1 | **Public facade** | Does not exist. `lib.rs` only *describes* `get_ui_tree` / `find_element` in its doc comment. | Add them as `pub fn` on a facade type that owns the backend + the cache. |
| 2 | **Walk bound (R4.1)** | **No `TreeBudget` type exists.** `DfsWalker` is unbounded. | Decide the bound; implement `TreeBudget` and enforce it during the walk. Truncation ⇒ `WalkReport.truncated = true`, never `Timeout`. |
| 3 | **Type bridge** | **Two type universes, unbridged** (`UiNode`/`RawNode` vs `TreeNode`/`Role`/`Rect`). | Pick (a) convert-at-the-seam or (b) implement `UiNode` for `TreeNode`; write it down. |
| 4 | **Walker → arena → normalizer** | `DfsWalker` yields `B::Node`; `NodeArena<RawNode>` and `Normalizer` exist but nothing feeds them. | Build the arena during the walk; normalize each node on the way in. |
| 5 | **Arena → `TreeNode`** | Nothing builds a `TreeNode` hierarchy from the arena. | Rebuild the hierarchy (arena has `parent`/`children`/`dfs_preorder`). |
| 6 | **Arena → addresser** | `Addresser::assign_ids_to_tree` exists; nothing calls it. | Call it **before** pruning (R6.1). |
| 7 | **Arena → pruner** | `TreePruner` exists; it filters a flat `UiNode` stream, not a `TreeNode` hierarchy. | Reconcile: the pruner's rules are role/name based and must be applied where the role is known. |
| 8 | **Pruned tree → encoder** | `encode_tree` exists; nothing calls it. | `encode_tree(&root, revision, coord, report)` — pruned, addressed tree only (R7.1). |
| 9 | **Cache** | `TreeCache` exists, generic over a fetch closure. | Wrap the whole walk in `get_or_try_fetch`; `invalidate` drives it. |
| 10 | **Error unification** | `IntrospectionError` exists; stages still return their own errors. | Everything leaves the facade as `Result<_, IntrospectionError>` via the `From` impls. |
| 11 | **`find_element` path** | `Query` AST + `matches()` exist; **no parser**, and it matches against `UiNode`, not `TreeNode`. | Write the grammar + parser; evaluate against the walked nodes; return matching `UITreeNode`s. |
| 12 | **Backend selection** | Only `backend-fixture` is a real `UiBackend`. `backend-linux` is a prototype. | A `#[cfg(target_os = …)]` selector returning `Box<dyn UiBackend>`, `UnsupportedPlatform` for the rest. The associated `Node` type usually makes a boxed selector awkward — a small object-safe wrapper trait, or normalize to `RawNode` at the seam, is the standard fix. **Do not contort the backend to fit the facade.** |
| 13 | **Server / MCP dispatch** | No MCP server. The harness has a Qt-UI IPC protocol. | Map the four methods onto the facade; assemble `{code,message,retryable,detail}`. |
| 14 | **CLI** | Placeholder that `exit(1)`s. | `tree`, `find`, `doctor`, `serve`. |
| 15 | **License** | This workspace has **no `license` field**. | The harness is closed-source commercial, permissive-only. **Settle the licence before copying the code.** |

**Rule for every seam:** if closing it means encoding a *decision* (what to
prune, how to match, what an id means), that decision belongs to the owning
module. The finalizer only calls it.

---

## The code this module defines

> **Placeholder skeleton, not final code.** It shows the shape to land and the
> order to land it in. Adapt names to the types that actually exist — the
> real stage APIs are in the table at the top of this card, and three of the
> types this skeleton assumes (`TreeBudget`, `TreeNode` from a walker,
> `CompiledSelector`) **do not exist yet**.

The facade lives in the core crate (`crates/ui-introspection/src/api.rs`),
re-exported from `lib.rs`.

> **Dependency-direction note.** `UiBackend` lives in the *sibling* crate
> `backend-trait`, not in the core (D9: "no I/O"; `backend-trait` is the OS
> seam). Depending on `backend-trait` from the core is the simple option and
> is what the skeleton assumes; the alternative is to define a trait in the
> core and map `backend-trait` onto it in the transport. **Take the first
> only deliberately** — it is the one place the finalizer can quietly violate
> D9. Record the choice in `chat/`.

```rust
//! The public facade — `finalizer`.
//!
//! The only place the pipeline stages are called in sequence. See
//! `docs/requirements.md` R1 and `modules/ui-introspection/finalizer.md`.
//!
//! Read-only (D1). No transport (D9). Every failure is a typed
//! `IntrospectionError`, never an empty result (D7, R5.1).

use std::sync::Arc;

use backend_trait::UiBackend;

use crate::cache::TreeCache;
use crate::encode::{encode_tree, EncodeError};
use crate::error::IntrospectionError;
use crate::tree::{Addresser, CoordSpace, NodeId, TreeNode, UITreeNode, WalkReport};

/// The bound every walk must carry (R4.1).
///
/// DOES NOT EXIST YET. `grep -rn TreeBudget crates/` returns nothing.
/// Decide it: max nodes, max depth, deadline, off-screen policy.
/// A deadline hit is a PARTIAL TREE + `WalkReport { truncated: true }`,
/// never `IntrospectionError::Timeout` (R4.4).
#[derive(Debug, Clone, Copy)]
pub struct TreeBudget {
    pub max_nodes: usize,
    pub max_depth: usize,
    pub deadline: std::time::Duration,
    pub max_off_screen: usize,
}

/// Options for one extraction. `Default` is the whole-tree, cached, bounded case.
#[derive(Debug, Clone)]
pub struct ExtractOptions {
    /// Scope the walk to this subtree; `None` = desktop root (R1.1).
    pub root_id: Option<NodeId>,
    /// Include children of collapsed containers (protocol §4, R8.2).
    pub include_collapsed: bool,
    /// The bound every walk must carry (R4.1).
    pub budget: TreeBudget,
}

/// The facade. Holds only the cache and the selected backend; it owns no tree
/// logic of its own.
pub struct Introspector<B> {
    backend: B,
    cache: TreeCache,
}

impl<B> Introspector<B> {
    pub fn new(backend: B) -> Self {
        Self { backend, cache: TreeCache::new() }
    }
}

impl<B: UiBackend> Introspector<B> {
    /// R1.1 — full or partial tree, rooted at the desktop when `root_id` is
    /// `None`. Cached; `invalidate` is what forces a refresh (protocol §4).
    pub fn get_ui_tree(
        &self,
        opts: ExtractOptions,
    ) -> Result<Arc<UITreeNode>, IntrospectionError> {
        // get_or_try_fetch caches the encoded snapshot and shares it by Arc —
        // a cache hit clones a pointer, not a tree (R11).
        self.cache.get_or_try_fetch(|| self.extract(opts))
    }

    /// R1.2 — targeted lookup without materializing a full tree.
    ///
    /// The query grammar and parser DO NOT EXIST YET — `query-engine` is an
    /// AST plus a matcher. Until the parser lands, return `InvalidQuery`
    /// — never an empty `Ok(vec![])`, because "syntax error" and "no match"
    /// must stay distinguishable (R5.1).
    ///
    /// The variant is `InvalidQuery { span: Option<[u32; 2]>, near:
    /// Option<String> }` — `span` is `[offset, length]` into the query
    /// string, and both fields are optional.
    pub fn find_element(
        &self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<UITreeNode>, IntrospectionError> {
        let _ = (query, limit);
        Err(IntrospectionError::InvalidQuery {
            span: Some([0, 0]),
            near: Some(query.to_string()),
        })
    }

    /// Drops the cached snapshot. A caller invokes this after every action
    /// (protocol §4). Returns the current revision.
    pub fn invalidate(&self) -> u64 {
        self.cache.invalidate()
    }

    /// The one place the stages run in order. The order is a correctness
    /// property: address before prune (R6.1), prune before serialize (R7.1).
    fn extract(&self, opts: ExtractOptions) -> Result<UITreeNode, EncodeError> {
        // 1. walk   — bounded traversal into the arena       (tree-walker)
        // 2. arena  — flat node storage                       (node-arena)
        // 3. norm   — OS role -> unified Role                 (normalizer)
        // 4. build  — arena -> TreeNode (raw tree)
        // 5. address— NodeId assignment, BEFORE pruning       (addresser, R6.1)
        // 6. prune  — semantic reduction, lossless for ids     (pruner, R7.1/R6.3)
        // 7. encode — flat id-graph JSON                       (encoder)
        //
        // Each step is a call into its module. If you are writing logic here
        // instead of calling a module, it is in the wrong place.
        let (root, coord, report): (TreeNode, CoordSpace, WalkReport) = todo!(
            "finalizer: bind to tree-walker/node-arena/pruner once they exist"
        );
        let mut root = root;
        Addresser::assign_ids_to_tree(&mut root);            // R6.1
        let revision = self.cache.revision();
        encode_tree(&root, revision, coord, report)          // R14
    }
}
```

---

## Implementation notes

- **Order is correctness, not taste.** `assign_ids_to_tree` must run before
  pruning (R6.1) and pruning before `encode_tree` (R7.1). Swapping them
  passes unit tests and ships wrong ids.
- **A truncated walk is a success.** R4.4: hitting the deadline returns the
  partial tree **plus** a `WalkReport` with `truncated: true` — never
  `IntrospectionError::Timeout`.
- **Cache key is the request.** Different `root_id` / `include_collapsed` are
  different snapshots.
- **`invalidate` after every action** is the caller's contract (protocol §4);
  the facade only has to make it cheap and correct.
- **`find_element` must not materialize a full tree** (R1.2). Evaluate the
  query during the walk, where possible.
- **The server assembles the wire error**, not the finalizer:
  `{code: err.code(), message: err.to_string(), retryable: err.retryable(),
  detail: …}` — the shared error crate deliberately carries no `serde`.
- **`Rect` vs `[f64; 4]`.** `node_arena::RawNode` uses `[f64; 4]`; the core's
  `TreeNode` uses `Rect`. The bridge must convert, and must decide the
  coordinate space once (protocol §7 declares a `CoordSpace` for the whole
  payload).
- **Node ids are not stable across mutations** (R6.5). Do not cache an id
  across an action, and do not pretend the facade can.

---

## The checklist

> Work top to bottom. Each line is verifiable. Tick it in this repo's
> `chat/to-do.md` **and** the harness's `chat/to-do.md`.
>
> **The end state: no `ui-introspection-module` folder in the harness repo,
> and a model that can call `get_ui_tree` and `find_element` for real.**

### Phase 1 — read and decide (before moving a single file)

- [ ] Read this repo's `chat/CURRENT.md`, `chat/journal/22-10-2026.md`, and the
      2026-10-22 decision record.
- [ ] Read the harness repo's `chat/CURRENT.md` and `chat/to-do.md`.
- [ ] Read the harness's `modules/ui-introspection/ui-introspection.md` and
      `_index/CONNECTIONS.md` — find every existing reference to the
      `ui-state-snapshot` product and to `get_ui_tree` / `find_element`.
- [ ] **Crate home: DECIDED — Option (A), the harness root becomes a Cargo
      workspace** (see § "Decide the crate home first"). Re-confirm and
      record it in the harness's `chat/decisions/`; if you disagree, write
      the reason there and follow it everywhere.
- [ ] **MCP stack: DECIDED — `rmcp = "=3.6.0"`**, official Rust SDK, Tier 1.
      The decision record is the harness's
      `chat/decisions/20261022-125339-opencode-the-model-facing-mcp-server-uses-rmcp-official-rust-sdk.md`
      (an earlier draft said "hand-rolled JSON-RPC" — **superseded**; do not
      resurrect it). Re-confirm; if you disagree, write the reason there and
      follow it everywhere. Note the two `thiserror` majors that will
      coexist, and read MCP spec `2026-07-28` (SEP-2106) before pinning the
      wire contract.
- [ ] **The daemon-lifetime prerequisite is understood before Phase 5 is
      planned.** Today `src/ipc/mod.rs` takes **one** connection
      (`max_instances(1)`, a single `accept()`), `serve_client` loops until
      that client disconnects, and `main.rs` prints "Shutdown complete." and
      the **daemon exits**. The daemon's lifetime is tied to the Qt UI's
      connection. Three changes follow, and they are Phase-1/2 work, not
      Phase-5 polish: the listener **loops** and serves the Qt UI and the MCP
      server concurrently; the daemon **outlives its clients** with an
      explicit shutdown owned by `session-lifecycle`; and the IPC protocol
      gains a **request/response shape with ids** so a tool call can await a
      result — including one blocked on operator consent. Nothing in Phase 5
      works until this lands.
- [ ] **Decide the licence** for this code and fill in the missing
      `license` field. The harness is closed-source commercial, permissive
      licences only. *(Do this before copying anything.)*
- [ ] Read `docs/decisions.md` D1, D7, D9, D16 and carry them into the
      harness's module card — they are binding on the harness module.

### Phase 2 — move the code

- [ ] Copy/move the crates to their target paths (table above). Use
      `git mv` where the history should follow the code.
- [ ] Fix the manifests: every moved crate inherits `version`, `edition`,
      `rust-version`, `publish`, `authors` and `[lints] workspace = true`.
      Add `tree-walker`, `query-engine`, `tree-pruner` to
      `[workspace.dependencies]`.
- [ ] `cargo build` and `cargo test --workspace` green **in the harness repo**
      before moving on. Baseline: **56 tests**.
- [ ] `cargo clippy --workspace --all-targets` → 0 errors.
- [ ] Reconcile, do not duplicate: the harness's `src/ipc/` and this repo's
      `crates/ui-introspection-server/` must not both end up serving the same
      wire protocol.
- [ ] Move `crates/backend-fixture` and the `tests/conformance/` suites with
      the code — they are the only way to test without a display.

### Phase 3 — move the docs

- [ ] `docs/protocol.md` and `docs/schema.md` → the harness's doc home,
      **unedited**. They are the wire contract the harness README already
      promises. *(If the schema changes during the move, change it in the
      source types and re-run the R14 test — never hand-edit the schema.)*
- [ ] `docs/requirements.md` → merged into the harness's
      `modules/ui-introspection/ui-introspection.md` (R-numbers are referenced by the code
      comments — keep them).
- [ ] `docs/decisions.md` (D1–D14) and `docs/engine-gate.md` → the harness's
      module card / docs. Mark D14 **open**; do not silently close it.
- [ ] `docs/dependencies.md` (licence audit) → the harness's `_shared/` or
      the module card's licence section.
- [ ] `modules/*.md` → merge with the harness's existing
      `modules/ui-introspection/ui-introspection.md`. **Replace** the `xa11y` row with what is
      actually there. Do not leave two conflicting cards.
- [ ] Update the harness's `_index/MODULES.md`, `_index/CONNECTIONS.md`,
      `CONTEXT.md`, `AGENTS.md`/`CLAUDE.md`, and `PLAN.md`.
- [ ] Split `chat/`: harness-specific notes go into the harness's `chat/`;
      this repo's history stays here.

### Phase 4 — build the finalizer (in the harness repo)

- [ ] **The walk bound.** Implement `TreeBudget`; enforce it in the walk.
      Truncation ⇒ partial tree + `WalkReport.truncated`, never `Timeout`.
- [ ] **The type bridge.** Convert `UiNode`/`RawNode` → `TreeNode`, or
      implement `UiNode` for `TreeNode`. Record which, and why.
- [ ] **The pipeline.** walk → arena → normalize → build → **address** →
      **prune** → encode, in that order (R6.1, R7.1).
- [ ] **No silent omission.** A node the backend could not serve is counted
      in `WalkReport`, not skipped quietly (D7).
- [ ] **The query grammar + parser.** String → `Query`. A syntax error is
      `InvalidQuery { span, near }`, never an empty result (R5.1).
- [ ] **The facade.** `get_ui_tree` / `find_element` / `invalidate`, all
      returning `Result<_, IntrospectionError>`.
- [ ] **The cache.** `get_or_try_fetch` around the walk; the cache key
      distinguishes `root_id` / `include_collapsed` (R6.4, R11).
- [ ] **Backend selection.** `#[cfg(target_os)]` selector; `Box<dyn UiBackend>`;
      `UnsupportedPlatform` elsewhere.
- [ ] **A conformance test for R1** — e.g.
      `tests/conformance/r01_public_surface.rs`: both verbs exist,
      `get_ui_tree` round-trips against `backend-fixture`, a malformed query
      returns `InvalidQuery` and not `Ok(vec![])`, and R1.3 is asserted by the
      **absence of any mutating `pub fn`**.
- [ ] `cargo test --workspace` green; `cargo clippy --workspace --all-targets`
      with no new `deny`-level findings.

### Phase 5 — make the model able to call it

**Stack: `rmcp` — the official Rust MCP SDK (Tier 1), over stdio.**
Full rationale in § "The transport is new work". Dependency:
`rmcp = { version = "=3.6.0", features = ["server", "macros", "transport-io"] }`
— pinned exactly, because `rmcp` has shipped 69 versions in 19 months.

- [ ] Create `crates/mcp/` — a **new binary**, `automatron-mcp`. It is a
      **stateless translator**: MCP in, harness IPC out. It owns no cache, no
      revision counter, no tree logic, no permission logic.
- [ ] Implement the tools with `rmcp`'s macros: `#[tool_router(server_handler)]`
      on the server struct, `#[tool(description = "…")]` on each handler,
      `Parameters<T>` for the arguments. `rmcp` handles `initialize`,
      capability negotiation, `tools/list`, `tools/call` and `ping` for you.
- [ ] **stdout carries JSON-RPC and nothing else.** All logging → stderr. A
      stray `println!` corrupts the stream.
- [ ] Define one params struct per tool (`GetUiTreeParams`,
      `FindElementParams`, …), derive `schemars::JsonSchema` on it, and let
      `rmcp` generate the `inputSchema`. Do **not** derive from the internal
      API types — the model must not choose the tree budget.
- [ ] The tool schemas match `docs/protocol.md` exactly.
- [ ] The server is a **client of the daemon**: it connects to the harness IPC
      socket and forwards. It does **not** open its own accessibility backend
      (R11, the audit trail, and one-owner-per-property all forbid it).
- [ ] `src/ipc/mod.rs` becomes **multi-client**: loop the listener and serve
      the Qt UI and the MCP server concurrently (today it takes one connection
      and `max_instances(1)`). *(Recorded as a Phase 1 prerequisite — do it
      before writing the MCP server, not after.)*
- [ ] **The daemon's lifetime is decoupled from client connections.** Today
      `main` exits when the single client disconnects. It must stay up until an
      explicit shutdown, owned by session-lifecycle — otherwise the MCP server
      only works while the desktop app is open.
- [ ] The IPC protocol gains a **request/response shape with ids**, so a tool
      call can await a result — including one blocked on operator consent.
- [ ] Typed errors surface as `isError` + `{code, message, retryable, detail}`
      — so "no match" and "extraction failed" stay distinguishable to the
      model. Use `rmcp::ErrorData` and `CallToolResult::is_error`.
- [ ] If the daemon is not running, `tools/call` returns a typed error naming
      `cargo run --bin automatron-harness` — it does not hang, and it does not
      spawn the daemon.
- [ ] Expose `get_ui_tree`, `find_element`, `invalidate`, `doctor`.
- [ ] **Prove it.** Start the server, list the tools, call `get_ui_tree` and
      `find_element` from a test client, and show the returned payloads.
      Use `backend-fixture` for the deterministic part; a live call needs a
      real accessibility session (Linux AT-SPI2, Windows UIA, macOS AX).
- [ ] A negative test: a malformed query returns the typed error, **not** an
      empty result.
- [ ] A read-only test scoped to the **ui-introspection module's** public
      surface — *not* to the whole MCP server, which will legitimately expose
      mutating tools (`click`, `type_text`) once virtual-input lands.
- [ ] The server is built so that adding the next capability group (§4.1
      file/command, §4.3 virtual input, §4.4 memory) is a new tool entry, not
      a redesign. The file/command tools must route through the daemon's
      permission gate, never through the MCP server.

### Phase 6 — dissolve the source repo

- [ ] No `ui-introspection-module` folder remains in the harness repo.
- [ ] This repo is left clean, with `chat/` explaining where everything went
      (one line per moved path family).
- [ ] The harness's `chat/` records the move: what moved, where, what was
      verified, and what is still open (D14, the engine gate, the live
      platform backends).
- [ ] The harness's `modules/ui-introspection/ui-introspection.md` is the single card for this
      module, with the real file layout, the real tool surface, and the
      real status.

---

## Definition of done

1. `cargo test --workspace` is green **in the harness repo**, including the
   new R1 conformance test, and the count is **≥ 56** (the baseline carried
   over from this repo).
2. `cargo clippy --workspace --all-targets` has no new `deny`-level findings.
3. The MCP tool surface is live and **demonstrably callable**: the tool list
   is inspectable, `get_ui_tree` and `find_element` return real payloads,
   and a malformed query returns the typed error.
4. `docs/requirements.md` R1 is ☑, the harness's `_index/MODULES.md` shows the
   module as implemented, and the harness's `AGENTS.md` progress table agrees.
5. The `ui-introspection-server` / `ui-introspection-cli` placeholders that
   `exit(1)` are either implemented or explicitly retired — no
   `exit(1)` placeholders survive.
6. **No `ui-introspection-module` folder remains in the harness repo.**

---

## Dependencies that do not exist yet

Build the finalizer **only after** these exist, or it will be a facade over
`todo!()`:

1. **A walk bound** (`TreeBudget`) — R4.1. Nothing exists.
2. **A query-string parser** — R5.1's `InvalidQuery` path. Nothing exists.
3. **A type bridge** — `UiNode`/`RawNode` ⇄ `TreeNode`. Nothing exists.
4. **A backend that is not a prototype** — `backend-fixture` works headlessly;
   `backend-linux` does not implement `UiBackend` yet.

Everything else exists. That is what makes this the last module.
