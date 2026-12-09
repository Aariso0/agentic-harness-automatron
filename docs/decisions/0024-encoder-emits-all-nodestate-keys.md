# 0024: Encoder emits all NodeState keys

- Status: accepted
- Date: 2026-10-20

## Context

An earlier blueprint proposed selective state emission: omit a state field when
it equals the role's default. The wire schema states the opposite: all five
keys (`e`, `f`, `c`, `sel`, `exp`) are always present, and absent-key-means-
default is not a rule.

The distinction is load-bearing. `None` means the OS did not report a value;
`Some(false)` means the OS reported false. Conflating them lets a caller act on
a disabled element.

## Decision

The encoder emits all five `NodeState` keys on every node. Selective emission
is not implemented.

## Alternatives considered

- **Implement selective emission as the blueprint described.** Rejected: it
  reintroduces the `None` versus `Some(false)` conflation and contradicts the
  normative schema.

## Consequences

- Payloads are slightly larger.
- `None` and `Some(false)` remain distinguishable on the wire.
- The schema and the encoder stay aligned; the R14 conformance test pins the
  shape.
