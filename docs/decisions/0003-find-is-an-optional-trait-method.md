# 0003: `find()` is an optional trait method

- Status: accepted
- Date: 2026-10-24

## Context

_Settled by: performance vs. correctness._

On some platforms a native locator is orders of magnitude faster. But a fast path
that is subtly different is **worse than no fast path**, because the divergence
is invisible until it acts on the wrong element.

Making the fast path optional lets a simple backend be simple while still
permitting a fast one — and the equivalence test means "fast" never becomes
"wrong."

## Decision

`find()` is optional. A backend implementing it natively gets a large speedup; a
backend returning `None` falls back to walk-and-filter.

**Both paths must produce identical results.** That equivalence is a conformance
test (R10), not a nice-to-have.

## Alternatives considered

None recorded.

## Consequences

**What would change our mind.**

Nothing. A mandatory fast path with no fallback would make every platform's worst
case the project's worst case.
