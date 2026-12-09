# 0002: Engine-agnostic `UiBackend` trait

- Status: accepted
- Date: 2026-10-24

## Context

_Settled by: the engine gate is unresolved._

The engine decision is **open**. Writing stages 2–8 directly against a specific
engine's API would mean rewriting them when the gate resolves, and it would mean
they cannot be tested until the engine lands.

The trait keeps the engine swappable and keeps every stage testable against the
fixture backend meanwhile.

## Decision

All platform access goes through one trait:

```rust
pub trait UiBackend: Send + Sync {
    fn desktop_root(&self) -> Result<NodeRef>;
    fn children(&self, node: NodeRef) -> Result<Vec<NodeRef>>;
    fn properties(&self, node: NodeRef) -> Result<RawNode>;
    fn find(&self, selector: &CompiledSelector) -> Result<Vec<NodeRef>>;
}
```

## Alternatives considered

None recorded.

## Consequences

**Cost, stated plainly.**

An abstraction over three genuinely different platforms can end up modelling the
lowest common denominator. **Watch for this.** If `UiBackend` grows awkward
accommodations, that is a signal the trait is wrong, not that the platforms are
awkward.
