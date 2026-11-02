# Functional Requirements

Numbered, testable statements. **Each has a corresponding test in
`crates/ui-introspection/tests/conformance/`.** A code change that contradicts one fails the build rather
than silently rotting the documentation.

Requirement identifiers are stable. Do not renumber; deprecate instead.

---

## R1 — Public surface

The crate exposes exactly two screen-reading operations and nothing else that
changes screen state.

- **R1.1** `get_ui_tree(root_id: Option<NodeId>) -> UITreeNode` — full or
  partial tree, rooted at the desktop when `root_id` is `None`.
- **R1.2** `find_element(query: &str) -> Vec<UITreeNode>` — targeted lookup
  without materializing a full tree.
- **R1.3** The public API contains **no** verb that clicks, types, moves a
  pointer, sends a key, or otherwise mutates screen state. Not behind a feature
  flag.

> **R1.3 is a safety property, not an API preference.** The emergency stop in the
> input layer works by clearing its action queue. An action issued from the read
> path sits outside that queue, so the stop would not stop it.

---

## R2 — Node data

Each node carries, at minimum:

- **R2.1** Normalized `Role`.
- **R2.2** Accessible name, as `Option<String>`.
- **R2.3** Bounding box, as `Option<Rect>`, in the snapshot's declared coordinate
  space.
- **R2.4** Interactive state: `enabled`, `focused`, `checked`, `selected`,
  `expanded` — each `Option<bool>`.
- **R2.5** Child references.
- **R2.6** Visibility.

**R2.2 / R2.4 tri-state rule.** `None` and `Some(false)` are different facts:
"the OS did not report it" versus "the OS reported false." Conflating them causes
actions against disabled or unchecked elements. Every OS-reported property is
`Option`. There is no default value anywhere in the node model.

---

## R3 — Role normalization

- **R3.1** Every OS-specific role maps to exactly one member of the unified
  `Role` enum.
- **R3.2** An unrecognized role maps to the closest unified role, or to
  `Role::Generic` — and emits a warning.
- **R3.3** A node is **never dropped** because its role was unrecognized.
- **R3.4** The controller receives an identical schema on every platform.

> R3.3 matters more than it looks. A missing node is indistinguishable from a
> node that was not reported, so the agent cannot tell "not there" from "not
> looked at." Losing information silently is the failure mode to design against.

---

## R4 — Bounded extraction

- **R4.1** Every walk is bounded by `TreeBudget`: max nodes, max depth, wall-clock
  deadline, off-screen tolerance.
- **R4.2** Every walk returns a `WalkReport` carrying `nodes_visited`,
  `truncated`, `elapsed`, and `cutoff_reason`.
- **R4.3** A truncated walk **always** sets `truncated: true` and a non-empty
  `cutoff_reason`.
- **R4.4** A walk that hits its deadline returns the partial tree, never an error
  and never a hang.

> R4.3 is load-bearing. A silently-truncated tree reads as "there is nothing
> there," and the agent will conclude the screen is empty.

---

## R5 — Failure semantics

- **R5.1** A failure is a **typed error**, never an empty result. "Extraction
  failed" and "there is nothing there" must never be indistinguishable to the
  caller.
- **R5.2** A node that vanishes mid-walk is skipped, counted, and the walk
  continues. One bad node must not lose the rest of the tree.
- **R5.3** An empty `children()` from a node that should have children is
  recorded as a **leaf**, distinct from an empty subtree.
- **R5.4** A degenerate or absent bounding box yields `None` and marks the node
  non-actionable. It is never fabricated as a zero rect.

---

## R6 — Node addressing

- **R6.1** Every node has a `NodeId` assigned **before** pruning.
- **R6.2** Ids are stable across walks of an unchanged tree.
- **R6.3** Pruning never shifts an id. An ancestor being hoisted does not
  renumber its descendants.
- **R6.4** A `NodeId` is sufficient to scope a subsequent `get_ui_tree(root_id)`.
- **R6.5** Ids are **not** guaranteed stable across tree mutations. Structural
  paths shift when nodes are inserted or removed. This limitation is documented,
  not a defect to be fixed.

> R6.5 bounds the intended use. Ids are sound for a post-action checkpoint
> (seconds apart, one element, small mutation). They are not sound for
> long-lived references, and nothing should treat them as such.

---

## R7 — Pruning

- **R7.1** Pruning runs before serialization. An unpruned tree is never shipped.
- **R7.2** Applied in order: degenerate bounds → off-viewport → redundant
  containers → structural collapse → invisible subtrees.
- **R7.3** Pruning is **lossless for addressing** (see R6.3).
- **R7.4** Removed nodes are counted and reported, not silently discarded.
- **R7.5** A pruned tree must retain every actionable element within the
  viewport.

---

## R8 — Visibility

- **R8.1** A hidden element is included in the snapshot, marked `visible: false`.
- **R8.2** Children of a **collapsed container** are excluded by default.
- **R8.3** R8.2 is overridable per query, so the caller can request a collapsed
  subtree explicitly.

> The asymmetry is deliberate. A closed menu is a small hidden node whose
> children are worth reporting. A collapsed 5,000-row tree view is a context
> explosion. Both are "hidden"; they are not the same problem.

---

## R9 — Query language

- **R9.1** Supported: `role`, `role[name='exact']`, `[name^='prefix']`,
  `[name*='substring']`, `[name$='suffix']`, direct child `a > b`, descendant
  `a b`, and `role:nth(n)` (1-indexed).
- **R9.2** A selector is parsed and compiled once, then evaluated many times.
- **R9.3** Evaluation prunes while matching. `find_element` never materializes a
  full tree.
- **R9.4** Invalid syntax produces a typed `InvalidQuery` error — never a silent
  empty match.

> R9.4: a selector that silently matches nothing is indistinguishable from a
> correct "not found," and the agent draws the wrong conclusion.

---

## R10 — Equivalence

- **R10.1** Where a backend implements native `find()`, its result is identical
  to the walk-and-filter result for the same query.
- **R10.2** This equivalence is asserted by test, for every selector form in R9.1.
- **R10.3** A backend that does not implement `find()` is not an error. It falls
  back to walk-and-filter.

---

## R11 — Caching

- **R11.1** Every response carries a monotonically increasing `revision`.
- **R11.2** A caller can always determine whether what it holds is current.
- **R11.3** The cache is explicitly invalidated by the input layer after every
  action.
- **R11.4** The TTL is short (~50 ms) and is a fallback, not the refresh
  mechanism. Actions drive refreshes.
- **R11.5** **Errors are never cached.** A failure is not a result.

---

## R12 — Coordinate spaces

- **R12.1** The snapshot declares its own `CoordSpace`: origin, scale, display
  rect, desktop bounds.
- **R12.2** `CoordSpace` travels with every `UITreeNode`.
- **R12.3** Windows per-monitor DPI is handled; scaling is not uniform across
  displays.
- **R12.4** macOS top-left origin is respected; no bottom-left assumption
  anywhere in the pipeline.
- **R12.5** A coordinate space mismatch is a **hard error**, never a silent
  conversion.

---

## R13 — Display confinement

- **R13.1** A snapshot describes exactly one display.
- **R13.2** The snapshot identifies which display.
- **R13.3** No operation reaches beyond the display the session was dispatched
  to.

> Confinement is a security requirement, not a convenience: it is what stops a
> session acting on a display it was not sent to.

---

## R14 — Serialization

- **R14.1** Minified JSON, short keys, no whitespace.
- **R14.2** Flat array with an id graph. Not nested subtrees.
- **R14.3** A pruned tree serializes under 100 KB on a typical desktop.
- **R14.4** The wire schema is documented in `docs/schema.md` and generated from
  the source types, so it cannot drift.

---

## R15 — Diffing

- **R15.1** Two snapshots can be diffed into `added`, `removed`, and `changed`.
- **R15.2** Diffing is a set operation over `NodeId`s, not a tree comparison.
- **R15.3** A change in a node's role, name, bounds, or state is detected as
  `changed`.
- **R15.4** A node whose `NodeId` is unchanged but whose content hash differs is
  reported as `changed`, not as unchanged.

> R15.4 is the case structural addressing alone gets wrong without the content
> hash: the same path holding a *different* button.

---

## R16 — Testability

- **R16.1** The core crate has no dependency on any transport, socket, CLI, or
  config-file crate.
- **R16.2** Stages 2–8 are testable with no display and no network.
- **R16.3** A fixture backend implements `UiBackend` with synthetic trees.
- **R16.4** Every requirement above has a named test in `crates/ui-introspection/tests/conformance/`.

---

## R17 — Untrusted content

- **R17.1** Text-bearing fields are identified as untrusted in the schema.
- **R17.2** Untrusted content is **marked, never sanitized**. Escaping or
  filtering a name field mangles legitimate UI and breaks the agent for no safety
  gain.
- **R17.3** The marking scheme is a documented decision, applied consistently
  across the wire format and the CLI.

> On-screen text is attacker-controlled — web pages, email, documents, other
> applications. It reaches an agent's context as if it were structure. R17.1
> exists so the receiving system can tell the difference. The exact scheme is
> open question 5; the *requirement* to mark is not.

---

## R18 — Dependencies

- **R18.1** Every dependency is licence-audited before adoption.
- **R18.2** The audit is **measured**, not inferred from the crate's reputation:
  read the manifest `license` field and what the package actually vendors.
- **R18.3** The exact version audited is recorded.
- **R18.4** Strong copyleft, source-available, non-commercial, and unlicensed
  dependencies are blockers.
- **R18.5** The extraction engine is pinned with an exact `=` version. 0.x
  series make `^` unsafe, because 0.15 → 0.16 is breaking.

---

## Requirement → test map

| Req | Test file | Status |
|---|---|---|
| R1 | `r01_public_surface.rs` | ☑ |
| R2 | `r02_node_data.rs` | ☐ |
| R3 | `r03_role_normalization.rs` | ☐ |
| R4 | `r04_bounded_walk.rs` | ☐ |
| R5 | `r05_failure_semantics.rs` | ☑ |
| R6 | `r06_addressing.rs` | ☑ |
| R7 | `r07_pruning.rs` | ☐ |
| R8 | `r08_visibility.rs` | ☐ |
| R9 | `r09_query_language.rs` | ☐ |
| R10 | `r10_equivalence.rs` | ☐ |
| R11 | `r11_caching.rs` | ☑ |
| R12 | `r12_coordinates.rs` | ☐ |
| R13 | `r13_display_confinement.rs` | ☐ |
| R14 | `r14_serialization.rs` | ☑ |
| R15 | `r15_diffing.rs` | ☐ |
| R16 | `r16_testability.rs` | ☐ |
| R17 | `r17_untrusted_content.rs` | ☐ |
| R18 | `r18_dependencies.rs` | ☐ |

> **Never delete or weaken a test to make the suite pass.** A removed assertion
> is a finding, not a fix. If a test is wrong, fix the test and record why in
> `docs/decisions.md`.
