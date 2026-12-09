# 0008: Revision-stamped cache, ~50 ms, explicit invalidation

- Status: proposed
- Date: 2026-10-24

## Context

_Settled by: staleness must be visible._

A cache here is a **correctness trade, not a free win.** Stale UI state causes a
caller to act on a screen that has moved.

Revision-stamping makes staleness **detectable** rather than silent: a caller can
always tell whether what it holds is current. Actions drive refreshes because
actions are the only thing that reliably changes the screen; TTL exists only to
collapse duplicate calls within a single action.

**Why 50 ms is a guess.**

Long enough to collapse duplicate calls inside one action; short enough that a
human-speed UI cannot meaningfully diverge. **This has not been measured.**
It is a starting point to tune against [open question 2](../../README.md#open-questions).

## Decision

```rust
pub struct TreeCache {
    tree:     RwLock<Option<UITreeNode>>,
    revision: AtomicU64,
    ttl:      Duration,      // default 50ms
}
```

- Every response carries a monotonically increasing `revision`.
- The caller calls `invalidate()` **after every action**.
- The TTL is a **fallback**, not the refresh mechanism.
- **Errors are never cached.**

## Alternatives considered

None recorded.

## Consequences

**What would change our mind.**

If the engine gate's Q4 finds change events, TTL becomes a genuine fallback and
`revision` becomes the change counter.
