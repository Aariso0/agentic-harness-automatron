# 0004: Synthesized `NodeId` = structural path + content hash

- Status: accepted
- Date: 2026-10-24

## Context

_Settled by: OS identity is not stable._

Three things need node identity, and no OS provides it:

1. `get_ui_tree(root_id?)` takes an optional subtree root — there must be
   something to pass.
2. Diffs — "return only what changed."
3. **Post-action checkpoints** — after an action, "is this specific element still
   here and in the same state?" That is one element addressed across two calls.

Raw OS handles do not survive: UIA elements re-resolve from a runtime-id; an
`AXUIElementRef` is valid only while the app's state is unchanged; AT-SPI2 D-Bus
object paths can be recycled. And the candidate engine's locators re-resolve on
**every call**.

So we must synthesize identity ourselves. The content hash is what distinguishes
siblings at the same index after a shift — without it, `0.3.1.7` holding a
*different* button would be reported as unchanged.

## Decision

```rust
NodeId = (structural_path, content_hash)
        e.g. 0.3.1.7          e.g. h(f9a2c1)
```

Ids are assigned **before pruning**, so pruning never shifts them.

## Alternatives considered

None recorded.

## Consequences

**Cost, stated plainly.**

**Structural ids are not stable across tree mutations.** Insert a node near the
top and every path below it shifts.

- **Sound** for the checkpoint case: seconds apart, one element, small mutation.
  That is the intended use.
- **Not sound** for long-lived references. Nothing may treat a `NodeId` as valid
  minutes later.

This limitation is inherent to path-based addressing, **not a bug to be
discovered in production.** It is recorded in R6.5 so it is a stated constraint
rather than a surprise.

**What would change our mind.**

If the engine gate's Q1 returns **yes** — a genuinely stable handle — prefer it,
and keep this as the fallback.
