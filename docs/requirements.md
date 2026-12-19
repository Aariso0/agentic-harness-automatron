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
> `docs/decisions/`.

---

# Part II — Harness contracts (v2)

R1-R18 describe the perception pipeline and are backed by
`crates/ui-introspection/tests/conformance/`. The requirements below are
product-level contracts for the host, the agent, and the safety layers. Each
lands with the module named in its test target; the map marks a **planned**
target, never a pre-declared empty file. Identifiers continue from R18 and are
never renumbered.

## R19 — Action safety

- **R19.1** `ui.act` accepts `node_id`, `action`, `args`, and `revision`. It
  accepts no coordinate, raw AT-SPI path, or free-form pointer event.
- **R19.2** A revision older than the current snapshot is refused before any
  mutation.
- **R19.3** An action not returned by `actions(node)` is refused with
  `ActionNotOffered`.
- **R19.4** A pointer fallback is chosen by the harness from the node's bounds;
  a coordinate-space mismatch is a hard error.
- **R19.5** The audit entry is written synchronously **before** the mutation.

## R20 — Candidate enumeration

- **R20.1** The list is deterministic, capped at 32, and contains no model call.
- **R20.2** Each candidate carries `node_id`, role, name, offered actions,
  bounds, app, and the revision it was built from.
- **R20.3** An empty list is a success; an unreadable tree is a typed error.
- **R20.4** A model never sees a raw tree, a filesystem path, or credential
  material.

## R21 — Consent

- **R21.1** Reads run free and are audited; every mutation prompts unless a
  session grant covers its capability.
- **R21.2** Session grants are per capability; a UI grant does not grant shell,
  writes, or credentials.
- **R21.3** Shell shows the literal argv and never receives a persistent grant.
- **R21.4** A mutation from a third-party server always prompts.
- **R21.5** A denial is `ConsentDenied`, never an empty success.
- **R21.6** Every consent decision is audited synchronously with its request id.

## R22 — MCP gateway

- **R22.1** One endpoint, a Unix socket under `$XDG_RUNTIME_DIR`, mode `0600`;
  no unauthenticated TCP.
- **R22.2** Tool names are `server.tool`, lowercase, stable.
- **R22.3** `tools/list` is dynamic; a crashed or quarantined server's tools
  disappear and a `tool_event` is emitted.
- **R22.4** Every call has a deadline and a cancellation token.
- **R22.5** Third-party results carry `untrusted: true` and the server
  fingerprint.
- **R22.6** Results are capped by bytes and nodes before the agent sees them.

## R23 — Server isolation

- **R23.1** A sandboxed server sees no `$HOME`, no session bus, no keychain, and
  no network unless its manifest grants it.
- **R23.2** A changed fingerprint requires re-approval before the next mutation.
- **R23.3** Every escape-suite case fails cleanly with a typed error, not a hang.
- **R23.4** The launcher never runs as root and never asks for a password.

## R24 — Desktop isolation

- **R24.1** In agent mode the agent uses its own seat; the user's pointer and
  focus never move.
- **R24.2** The agent cannot act on a user-seat window from the agent desktop;
  the task must switch to takeover.
- **R24.3** Takeover is explicit, announced, and names the target window before
  the first action.
- **R24.4** A kill stops the compositor, its apps, and input within 1 s.

## R25 — Agent loop

- **R25.1** The loop stops at 40 steps, 10 minutes, the token cap, or 3
  consecutive failures, then asks.
- **R25.2** Kill cancels in-flight work in under 500 ms.
- **R25.3** A denied consent is a normal branch, not a crash or a retry.
- **R25.4** Provider settings (key, model, and any base URL) are stored only in
  the OS keyring — never in a project-owned file, log, event payload, or harness
  process; no configured provider means local-only mode with a clear state.
- **R25.5** Tool arguments are validated against the live schema before dispatch.
- **R25.6** A configured provider routes prompts to the selected endpoint: the
  palette turns blue while waiting, then shows the reply and restores the
  previous status. An OpenAI-compatible endpoint may be keyless but must supply a
  base URL and model.
- **R25.7** A provider failure is a typed error: its message is shown with the
  key redacted, and the previous status and tone return.

## R26 — Local grounding

- **R26.1** The local model scores a closed candidate list and emits no text,
  tool call, or coordinate.
- **R26.2** The escalation threshold is derived from the shipped eval report.
- **R26.3** Planner-only mode passes the same fixture suite.
- **R26.4** An artefact that fails signature or hash verification is refused.

## R27 — Voice

- **R27.1** No audio, transcript, or embedding leaves the host.
- **R27.2** Activation is push-to-talk; there is no always-listening path.
- **R27.3** A missing or lost device is a typed error, not an empty transcript.
- **R27.4** A transcript is persisted only by an explicit memory write through
  the gate.

## R28 — Packaging

- **R28.1** No component runs as root; `/dev/uinput` is reached through a udev
  group.
- **R28.2** Upgrade and uninstall are owned by the distro package manager.
- **R28.3** The product never self-updates a binary; models are signed data.
- **R28.4** A clean VM passes install → key → one task, then upgrade, then
  uninstall, with no root prompt from the UI.

## Part II → test map

| Req | Target (planned) | Module |
|---|---|---|
| R19 | `crates/ui-action/tests/act_conformance.rs` | `ui-action` |
| R20 | `crates/ui-action/tests/candidates_conformance.rs` | `ui-action` |
| R21 | `tests/consent_v2_conformance.rs` | `fs-permission-gate` |
| R22 | `crates/mcp-host/tests/gateway_conformance.rs` | `mcp-host` |
| R23 | `crates/sandbox/tests/escape_suite.rs` | `sandbox` |
| R24 | `crates/desktop-session/tests/isolation.rs` | `desktop-session` |
| R25 | `crates/agent/tests/loop_conformance.rs` | `agent` |
| R25.4, R25.6, R25.7 | `crates/desktop-ui/src/llm.rs`, `crates/desktop-ui/web/render.test.mjs` | `desktop-ui` |
| R26 | `crates/model-runtime/tests/eval_set.rs` | `model-runtime` |
| R27 | `crates/voice/tests/local_audio.rs` | `voice` |
| R28 | `packaging/tests/clean-vm.sh` | `packaging` |

A requirement is not "covered" until its target exists and asserts the
behaviour. Until then the row is a build instruction, not evidence.
