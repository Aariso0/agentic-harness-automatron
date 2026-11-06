---
module: ui-action
status: drafted
consumes: [ui-state-snapshot, permission-decision, input-action-result]
produces: [ui-action-candidate, input-action-result, ui-state-snapshot]
last-updated: 2026-11-03
---

# What it does
Turns perception into a **safe, named action**: enumerates the closed candidate
list the grounder scores (`ui.candidates`), and executes one action against one
resolved node (`ui.act`). It is the only place a UI mutation enters the harness,
and it accepts a node id plus an action name — never a coordinate from a model.

# In Use
- [ui-introspection](https://docs.rs/serde/) — the read-only facade
  (`get_ui_tree`, `find_element`, `invalidate`) and the `NodeId` vocabulary.
  Reused, not reimplemented: actions must see exactly what perception sees.
- [backend-trait](https://docs.rs/serde/) — the new `UiActionBackend`
  (`actions`, `invoke`); the read trait stays read-only.
- [virtual-input](https://docs.rs/serde/) — pointer and keyboard injection for
  actions a node does not expose natively.
- [rullama-permission](https://docs.rs/crate/rullama-permission/latest) — the
  policy engine, through `fs-permission-gate`. **Do not bump from 0.12.0.**
- [serde](https://serde.rs/) / [serde_json](https://docs.rs/serde_json/) — the
  candidate and action payloads.
- [tokio](https://tokio.rs/) — the consent wait and the action task.

### License audit
Checked 2026-11-03. Every item is already a workspace dependency or is audited
on its own card; no new licence surface.

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| rullama-permission 0.12.0 | `MIT OR Apache-2.0` | Allowed | Elect MIT. Pinned: the absolute floor was measured against it. | None |
| serde / serde_json 1.0 | `MIT OR Apache-2.0` | Allowed | Elect MIT. | None |
| tokio 1.54.1 | `MIT` | Allowed | MIT only. | None |

# Excluded
- **Action verbs in `ui-introspection`.** The read path stays provably
  read-only (R1.3). `ui.act` lives here, downstream of the gate.
- **Model-chosen coordinates.** The model picks a `node_id` from the candidate
  list. A coordinate fallback is chosen by this module from the node's bounds,
  recorded in the audit entry, and never accepted as input.
- **Planning and scoring.** Candidate enumeration is deterministic; the score
  comes from `model-runtime` or the planner. This module does not rank by
  meaning.
- **A silent retry on a stale revision.** One retry is allowed only after a
  re-resolve that returns the same semantic target; otherwise the call fails
  typed so the agent re-plans.
- **Unbounded candidate lists.** At most 32. An unbounded list is a token bomb
  and a scoring-quality problem at the same time.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| Language | Rust | 1.88+ | Workspace baseline. |
| Perception | `ui-introspection` | workspace | One tree, one revision, one cache. A second walk would disagree with `get_ui_tree`. |
| Actions | `UiActionBackend` in `backend-trait` | workspace | `actions(node)` + `invoke(node, action, args)`; AT-SPI-first on Linux. |
| Fallback input | `virtual-input` | workspace | Only when the node exposes no action. |
| Policy | `fs-permission-gate` | workspace | Every mutation asks for a `permission-decision`; no local allow-list. |
| Runtime | `tokio` | 1.54.1 | Bounded consent wait and action timeout. |
| Serialization | `serde` / `serde_json` | 1.0 | Shared with `harness-ipc`. |

# File & Folder Layout
```
crates/ui-action/
  Cargo.toml
  src/lib.rs        ← ActionService facade: candidates(), act()
  src/candidates.rs ← deterministic enumeration and the ≤32 cap
  src/score.rs      ← feature extraction (role, visible, enabled, overlap, recency)
  src/act.rs        ← re-resolve, revision check, action check, gate, invoke
  src/fallback.rs   ← bounds-derived pointer path when no native action exists
  tests/            ← stale revision, gone node, disabled node, no action,
                       revision change between candidates and act, audit entry
```

# Setup Sequence
1. Land the `UiActionBackend` trait in `backend-trait` first. `ui-action` cannot
   compile against a read-only seam.
2. Implement `candidates(task, session, limit)`: walk the current tree, keep
   nodes with an actionable role, visible, enabled, on-screen bounds, and
   non-empty name; score by token overlap with the task plus focus/recency;
   truncate to `limit` (max 32).
3. Implement `act(session, node_id, action, args, revision)` in this order:
   reject a stale revision → re-resolve the node → confirm the action is offered
   → ask the gate → invoke via AT-SPI → fall back to bounds-derived input only if
   no action is offered → `invalidate()` → return the new revision.
4. Write the audit entry **before** the mutation, with the resolved target, the
   action, the method (`atspi` or `virtual-input`), and the request id. A crash
   mid-action must still leave a record of intent.
5. Expose both as MCP tools through `mcp-host`: `ui.candidates`, `ui.act`.

# Why this shape
- **The shortlist is the safety boundary.** The model never sees the tree and
  never returns a coordinate. The worst it can do is choose a wrong item from a
  list the harness built.
- **Revision is a precondition, not a hint.** Candidates carry the revision they
  were built from. Acting on a stale list is refused; a screen that moved is the
  most common cause of a wrong click.
- **AT-SPI first, pointer second.** A native action is scoped to the widget and
  survives occlusion; a pointer event is a coordinate guess. The fallback exists
  because coverage is uneven, not because it is equal.
- **One audit writer.** This module asks the gate and hands it the target; the
  gate writes. A second writer would interleave and lose ordering.

# Connections
- **Consumes:** `ui-state-snapshot` (tree and revision),
  `permission-decision` (the gate), `input-action-result` (the injection layer).
- **Produces:** `ui-action-candidate` (for `model-runtime` and `agent`),
  `input-action-result` (for the transcript and `mcp-host`), and a refreshed
  `ui-state-snapshot` after invalidation.

# Open Questions
None. The actuation path and the consent contract are decided; the Linux
coverage number is a Gate 1 measurement, not a design question.

# Implementation Notes
- **`ElementStale` is expected.** A node that vanished between candidates and
  act returns `NodeGone`; the agent re-reads. It is not retried blindly.
- **Disabled is not clickable.** `enabled: false` is refused with
  `ActionNotOffered`, even if the backend would accept the call.
- **Coordinates are derived, never supplied.** The fallback computes the centre
  of the node's bounds in the snapshot's `CoordSpace`; a mismatch is a hard
  error (R12.5).
- **Kill clears the queue.** `virtual-input` drops queued actions on a kill; an
  `act` in flight is cancelled, and the audit entry already exists.
