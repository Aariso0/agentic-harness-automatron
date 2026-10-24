---
name: encoder
description: Minified JSON serialization of the UI tree.
status: implemented
last-updated: 2026-10-20
---

# Module: encoder

## Responsibility
Serializes the pruned, addressed UI tree into a compact, ID-addressed JSON format.
Optimizes the payload specifically for the token budget of an LLM context window.

## Exact Stack
- `serde` / `serde_json` (Industry Standard)

## Why this shape
- **Flat ID-Graph:** Instead of nested JSON (which repeats keys like `"children": [...]` thousands of times), it uses a flat array of nodes where parents reference children by their `NodeId`. This significantly reduces the repetitive structural overhead.
- **Short-Key Minification:** Uses single-character keys for the wire format (e.g., `i` for ID, `r` for role, `n` for name, `b` for bounds). This reduces the raw character count by ~40% compared to descriptive keys.
## Selective State Emission
- Only emits state fields (`enabled`, `focused`, `checked`) if they differ from the role's default state. This avoids shipping redundant "true/false" values for every node.

  > **Superseded.** `docs/schema.md` §4 is normative: all five state keys are
  > **always present**, and absent-key-means-default is explicitly *not* a rule
  > (R2.4 — `None` and `Some(false)` are different facts). The encoder therefore
  > emits all five keys. See `chat/decisions/` for the record.
- **Coordinate Compression:** Bounds are emitted as a compact integer array `[x, y, w, h]`. If the `CoordSpace` is logical, it omits the scale factor per-node and provides it once per snapshot.

## Connections
- Consumes: `addresser` (Uses final `NodeId`s).
- Consumes: `pruner` (Processes the pruned semantic tree).
- Produces: The final JSON payload for the IPC shell.

# Excluded
- Does not perform pruning or filtering (delegated to `pruner`).
- Does not handle the actual socket transport (delegated to `ui-introspection-server`).

# Implementation Notes
- **Wire Format Example:**
  `{"i":7,"r":"button","n":"Save","b":[100,200,80,24],"s":{"e":true},"k":[8,12]}`
- **Token-First Design:** The layout is designed to be easily "tokenized" by LLMs, using delimiters that don't create unnecessary fragments.
- **Revision Stamping:** Every payload includes a `revision` number, allowing the agent to detect if its cached perception is stale.

## Exact Stack
- `serde` / `serde_json` (workspace-pinned) — the wire types are `Serialize`/`Deserialize`.
- `thiserror` (workspace) — `EncodeError`.
- No new dependencies. Std-only otherwise.

## Why this shape
See the module doc in `crates/ui-introspection/src/encode.rs` and
`docs/schema.md` for the full rationale: flat id-graph (size + diffability),
short keys (token cost), coordinate metadata once per snapshot, and full state
emission (schema §4).

## Connections
- Consumes: `addresser` — reads synthesized `NodeId`s (must run first, R6.1).
- Consumes: `pruner` — serializes whatever (pruned) `TreeNode` it is handed.
- Produces: `to_json` / `to_writer` payloads for the IPC shell.

# Excluded
- Does **not** prune or filter (that is `pruner`, R7.1).
- Does **not** perform addressing (that is `addresser`, R6.1) — a missing id is a
  typed `EncodeError::MissingNodeId`.
- Does **not** transport bytes (that is `ui-introspection-server`).

# Implementation Notes
- **API:** `encode_tree(root, revision, coord, report) -> Result<UITreeNode, EncodeError>`,
  `to_json(&UITreeNode) -> Result<String, EncodeError>`,
  `to_writer(w, &UITreeNode) -> Result<(), EncodeError>`.
- **Measured size:** ~200 bytes/node; a realistic pruned desktop (~500 nodes)
  serializes just under the 100 KB ceiling (R14.3). The dominant per-node cost
  is the 16-hex content hash carried on every `NodeId` — paid twice per edge.
- **Conformance:** `tests/conformance/r14_serialization.rs` (R14.1–R14.4 + a
  lossless round-trip and the typed-error path).
- **Open:** R14.4 claims `docs/schema.md` is generated from source. No
  `gen-schema` binary exists yet — **deferred**; the test asserts the documented
  shape in the meantime. Tracked as a follow-up.
