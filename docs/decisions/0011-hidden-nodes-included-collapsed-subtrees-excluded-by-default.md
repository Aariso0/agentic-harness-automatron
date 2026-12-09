# 0011: Hidden nodes included; collapsed subtrees excluded by default

- Status: proposed
- Date: 2026-10-24

## Context

_Settled by: payload size vs. coverage._

The asymmetry is deliberate. A closed menu is a small hidden node whose children
are worth reporting. A collapsed 5,000-row tree view is a context explosion.
Both are "hidden"; they are not the same problem.

The first rule keeps the information available without inflating the payload —
a hidden node is one node, not a subtree.

## Decision

- A **hidden element** is included in the snapshot, marked `visible: false`.
- Children of a **collapsed container** are excluded by default.
- The second is overridable per query.

## Alternatives considered

None recorded.

## Consequences

**What would change our mind.**

If measurement shows callers routinely need collapsed subtrees, the default
flips. **This is [open question 3](../../README.md#open-questions) and it is not
settled.**
