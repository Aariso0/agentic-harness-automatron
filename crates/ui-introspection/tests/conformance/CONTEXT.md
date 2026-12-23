# `tests/conformance` — The Conformance Suite

**Every numbered requirement in [`docs/requirements.md`](../../../../docs/requirements.md)
is executable. Code that contradicts one fails the build.**

Documentation that cannot be tested rots quietly, and a requirement nobody can
check is a suggestion. This folder makes each one a test.

---

## The map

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

Requirement ids are **stable**. Do not renumber — deprecate instead. The ids are
referenced from the README, the wire schema, and decision records, and renumbering
breaks all three silently.

**R18 is a build-time check, not a unit test.** It reads the manifests and asserts
every direct dependency has a row in
[`docs/development/dependencies.md`](../../../../docs/development/dependencies.md) §3. That is how the
licence-audit policy stops being a policy and becomes a fact.

---

## Wiring a test up

Add a `[[test]]` entry to
[`Cargo.toml`](../../Cargo.toml), pointing at the file:

```toml
[[test]]
name = "r04_bounded_walk"
path = "tests/conformance/r04_bounded_walk.rs"
```

**Targets are declared as they are written, not pre-declared.** An empty
pre-declared test file would pass, and a passing empty test is a silent hole —
strictly worse than a missing one, because it looks like coverage.

---

## How to write one

```rust
//! R4.3 — A truncated walk always sets `truncated: true` and a non-empty
//!         `cutoff_reason`.
//!
//! Why it matters: a silently-truncated tree reads as "there is nothing there,"
//! and the caller concludes the screen is empty.
//!
//! Spec: docs/requirements.md § R4.3

use ui_introspection::*;

/// Build a tree with more nodes than the budget allows, walk it, and assert the
/// report says so rather than presenting a partial tree as complete.
#[test]
fn truncated_walk_always_reports_its_cutoff() {
    // ... build a 500-node fixture, walk with max_nodes = 100 ...

    let tree = /* ... */;
    assert!(tree.report.truncated, "walk hit its budget but did not say so");
    assert!(tree.report.cutoff.is_some());
}
```

Three habits:

1. **Quote the requirement at the top of the file.** The test then reads as a
   statement, not an implementation, and a reviewer can check it against the spec
   without opening two files.
2. **Say *why it matters*,** in terms of what breaks for the caller. That is what
   stops a future change from "simplifying" the assertion away.
3. **Test through the public API only.** See [`../CONTEXT.md`](../CONTEXT.md).

---

## Rules

> **Never delete or weaken a test to make the suite pass.**

A removed assertion is a finding, not a fix. If a test is wrong, **fix the test**
and record why in [`docs/adr/`](../../../../docs/adr/).

The same applies to a requirement: if one turns out to be wrong, change the
requirement and note it. Do not leave the code and the spec disagreeing quietly.

---

## Status

**Most rows are unchecked.** The table above is the source of truth: R1, R5,
R6, R11 and R14 have executable tests; the rest do not yet. A requirement with
no test is not "probably fine." It is unverified, and the project cannot claim
conformance until the row is ticked.