# The Engine Gate

> ⚠️ **Blocking decision. No stage 2+ work should be finalized against a
> particular engine until this resolves.**

The extraction engine — the crate that talks to UIA / AXUIElement / AT-SPI2 — is
**undecided**. This file records what is known, what must be measured, and where
the answer goes.

---

## 1. Decision rule

State this first, so the spike is not an open-ended exploration:

> If the candidate provides a **stable node handle** (Q1 = yes) **and** native
> `find()` can be made to agree with walk-and-filter (Q2), take it. It handles
> the platform breadth that would otherwise dominate this project's effort.
>
> If Q1 = **no** and stable identity must be cheap, we may be better off owning
> the three platform backends ourselves.

The alternative in full: implement UIA, AXUIElement, and AT-SPI2 behind our own
`UiBackend` trait. Full control over node identity, no action verbs to withhold,
no third-party surprises — and three platform backends to write, test, and
maintain ourselves.

---

## 2. Pre-spike observations

Evaluated **2026-09-30**. Recorded here so the spike does not repeat the desk
work.

The leading candidate is **`xa11y`** — a unified accessibility wrapper covering
all three platforms with CSS-like locators.

| Observation | Consequence |
|---|---|
| Locators **re-resolve on every call** | No stable element handle → the synthesized `NodeId` is **mandatory**, not optional. |
| Ships **action verbs** (`press`, `focus`, `blur`, `toggle`, `expand`, `collapse`, `select`, `set_value`, `type_text`, `increment`, `decrement`, `show_menu`) on the same locator handle used for reads | A read-only backend must **actively withhold** them. Leaking them puts input injection inside the one component with no permission gate and no emergency stop. |
| `default = ["cli"]` ships a CLI binary | A library consumer wants `default-features = false`. |
| **MSRV 1.88**, 0.x versioning (0.15 → 0.16 is breaking), ~28 releases in ~6 months, single publisher | Must be pinned with `=`. "Latest" is a build-time accident waiting to happen. |
| MIT at every published version | No licence blocker; distribution model recorded as source-available commercial ([`dependencies.md`](../../development/dependencies.md) §2), under which MIT is acceptable. |

**None of this is a verdict.** It is the input to the spike.

### Measured alongside it: AT-SPI2 directly

A Linux prototype now exists in-tree:
[`crates/backend-linux`](../../../crates/backend-linux/CONTEXT.md),
walking the accessibility bus with `atspi 0.30.0`. Measured **2026-10-02**:

| Observation | Consequence |
|---|---|
| `atspi 0.30.0` is `Apache-2.0 OR MIT`, MSRV 1.77.2, newest published version | No licence blocker for the Linux backend, where `xa11y` being MIT was merely "almost certainly fine". Full 102-package transitive tree audited: clear. |
| Pure Rust over `zbus`; bundles the D-Bus transport and the protocol definitions | The card's planned direct `zbus` dependency is redundant — one crate owns the protocol. |
| Walk is **one blocking D-Bus round-trip per node property** | Async snapshotting and cache-first `Cache.GetItems` are **unimplemented**, not unproven. The `get_ui_tree` < 500 ms target is not met by this code. |
| Every property read currently swallowed with `.ok()` | Acceptable for a dump tool; **incompatible with D7**. Must be fixed in the adapter, not inherited by it. |
| No `UiBackend` impl, no `NodeId` synthesis, no `TreeBudget` | Q1 and Q2 are **unanswered** by this work. Nothing here bears on them. |

**This is not a verdict on `xa11y` either.** It removes one reason *not* to own the
Linux backend — licence risk and MSRV are both clear — and adds a reason to
consider the hybrid path. Q1–Q7 still need the spike.

---

## 3. The spike

**Task 0. Everything else waits.** Time-box it.

### Q1 — Stable node handle? *(the most important question in the project)*

Does the candidate expose an identity that survives re-walks?

- **Yes** → the synthesized `NodeId` becomes a fallback rather than the design,
  and `Addressing` in the README gets substantially simpler.
- **No** → it is mandatory, and the whole design is shaped by it.

Write the experiment down. "It seems to work" is not an answer.

### Q2 — Equivalence

Can its native `find()` be made to return the **same result** as our
walk-and-filter path, for the same query, on all three platforms?

Both must be **correct**. Speed is a bonus. A fast path that is subtly different
is worse than no fast path, because the divergence is invisible.

This becomes a conformance test (R10), not a one-time check.

### Q3 — Real latencies

p50 / p95 for both paths, **on an actual desktop**, with the numbers recorded.

A fixture tree has no realistic node count and will flatter every number in the
performance table. Measure on a real desktop or the table is fiction.

### Q4 — Change events

Does it expose anything resembling a **subscription** — a change feed, a focus
event, a tree-mutation signal? Or is polling the only option?

This decides [open question 4](../../status.md#open-questions), and it decides
whether `revision` is a change counter or merely a build counter.

### Q5 — Role coverage

Do its role tables cover all three platforms well enough that our
`normalize/tables/` stays thin glue? Or would we be re-implementing most of the
mapping anyway?

### Q6 — `strict-roles`

Does its `strict-roles` feature do what our strictness rule needs (R3.2 — an
unrecognized role maps to `Generic` plus a warning, never a drop)?

**Check this before hand-rolling `normalize/`.**

### Q7 — Chromium / Electron coverage

Does it see inside web content?

This is the "blank window" problem. Chromium and Electron apps often expose little
or nothing to the native accessibility API, so a controller goes blind inside a
large share of real productivity apps.

**This is a known open risk, not a new discovery.** A previous iteration of this
design solved it using the Chrome DevTools Protocol and treated it as a
priority. That approach was dropped during a later rewrite and **nothing replaced
it**. If Q7 comes back "no," that is a **scope decision to escalate**, not a bug
to patch — and it must not be quietly dropped a second time.

---

## 4. Deliverable

Fill this in. Do not delete a question — answer it or mark it unresolved with
what would resolve it.

```markdown
## Spike report — <date>

**Candidate:** <name + exact version>
**Platforms tested:** <which>
**Verdict:** adopt | adopt-with-caveats | reject | unresolved

### Answers

| # | Question | Answer | Evidence |
|---|---|---|---|
| Q1 | Stable node handle | | <what you did, what you observed> |
| Q2 | Equivalence | | |
| Q3 | Latencies (real desktop) | | <p50/p95, both paths, platform> |
| Q4 | Change events | | |
| Q5 | Role coverage | | |
| Q6 | strict-roles | | |
| Q7 | Chromium/Electron | | |

### Decision

<adopt / reject / unresolved, and why>

### Consequences for the design

<what changes in Addressing, the NodeId scheme, the cache, or the scope>

### What was measured that contradicts the README

<be specific. This is the most valuable section.>
```

> **Record a negative result.** A measured "no" is worth more than an unmeasured
> guess, and it saves the next person two weeks.

> **An honest "unresolved, here is the next experiment" beats a confident
> guess.** If you cannot decide, say what you measured and what would decide it.

---

## 5. If neither option is attractive

Worth stating before the spike, so the third path is not forgotten:

- **Hybrid** — own the platform backends for the OSes where identity is
  cheapest to do well, delegate the rest. Costs two implementations instead of
  one. Justify it in the report.
- **Defer** — build stages 2–8 against the **fixture backend** and defer the real
  engine by one increment. This is viable because the fixture backend is
  mandatory anyway, and it means the spike can be time-boxed properly rather
  than blocking everything.

If the spike is dragging, **defer is the correct answer**, not "pick one and
move on."