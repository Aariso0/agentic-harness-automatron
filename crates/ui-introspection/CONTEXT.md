# `crates/ui-introspection` — The Core

★ **The core crate.** Everything else is a shell around this.

Turns the host OS accessibility layer into the **spanning tree** — a structured,
hierarchical snapshot of what is rendered on screen — and exposes it over two
read-only operations.

---

## The two rules that are absolute here

1. **Read-only.** No public API mutates screen state. Not behind a feature flag,
   not "for internal use." If the underlying engine can act, that capability is
   **not wrapped**. See [`../../docs/decisions.md`](../../docs/decisions.md) D1.
2. **No I/O.** Dependencies are `serde`, `serde_json`, `thiserror`. **Nothing
   else.** No transport, no socket, no CLI, no filesystem. See D9.

Rule 2 is not stylistic — it is the only way to get CI coverage on a crate whose
entire subject is a thing you cannot see in a test runner.

---

## Layout

```
src/
├── lib.rs           public API
├── error.rs         typed errors, distinct variants, never an empty result
├── backend/
│   ├── mod.rs       UiBackend, NodeRef, RawNode — reads ONLY
│   └── fixture.rs   synthetic trees; MANDATORY, see below
├── tree/            the spanning tree
│   ├── mod.rs       builder, TreeBudget, WalkReport
│   ├── node.rs      Node, NodeId, NodeArena
│   ├── walk.rs      bounded depth-first traversal
│   ├── prune.rs     redundancy elimination
│   └── coords.rs    coordinate-space normalization
├── normalize/       OS role -> Role enum
│   ├── mod.rs       Role + mapping tables
│   └── tables/      per-platform role tables
├── query/           selector engine
│   ├── mod.rs       Query, parse, compile
│   └── eval.rs      matcher
├── diff/            snapshot -> delta
└── cache.rs         revision-stamped freshness window
```

---

## The public API is two operations

```rust
fn get_ui_tree(root_id: Option<NodeId>) -> Result<UITreeNode>;
fn find_element(query: &str) -> Result<Vec<UITreeNode>>;
```

Everything else is an implementation detail. **If you find yourself adding a third
public operation, you are probably adding a convenience the caller can build from
these two — or adding an action verb. Check which.**

---

## What goes wrong here

| Module | The failure that actually happens |
|---|---|
| `tree/walk.rs` | Unbounded. One slow provider stalls everything. Enforce `TreeBudget`. |
| `tree/node.rs` | One bad node loses four thousand good ones. Handle each failure mode individually. |
| `normalize/` | An unrecognized role is dropped instead of mapped to `Generic`. **Silent data loss.** |
| `tree/prune.rs` | Pruning shifts addresses. Ids are assigned **before** pruning. |
| `tree/node.rs` | Ids assumed stable across mutations. They are not — see D4. |
| (serde) | Nested subtrees instead of an id graph. Bloats the payload. |
| `cache.rs` | Caching errors, or caching too long. **Never both.** |

---

## The fixture backend is mandatory

`backend/fixture.rs` is part of the deliverable, not a convenience to add later.

Without it there is **no way to test stages 2–8 in CI**, and a crate testable
only by staring at a screen will rot — the bugs it accumulates will be the ones
that appear once, on someone else's desktop, unreproducibly.

It also makes the engine gate genuinely deferrable: this crate does not depend on
the engine decision, so the spike can be time-boxed properly instead of blocking
everything.

---

## Tests

- **Unit tests** live beside the code they cover.
- **Conformance tests** live in [`tests/conformance/`](tests/CONTEXT.md) — one
  named test per requirement in [`docs/requirements.md`](../../docs/requirements.md).

**Assert on structure and semantics, never on volatile values.** Never assert a
node count against a real desktop; assert *shape*.

---

## See also

| | |
|---|---|
| Design | [`README.md`](../../README.md#the-spanning-tree-stage-by-stage) |
| Requirements | [`docs/requirements.md`](../../docs/requirements.md) |
| Wire schema | [`docs/schema.md`](../../docs/schema.md) |
| Decisions | [`docs/decisions.md`](../../docs/decisions.md) |