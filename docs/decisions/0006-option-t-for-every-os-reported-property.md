# 0006: `Option<T>` for every OS-reported property

- Status: accepted
- Date: 2026-10-24

## Context

_Settled by: information loss._

These are different facts. Conflating them is how a caller ends up acting on a
disabled element because `checked: false` was really `checked: unknown`.

The same principle produces two hard rules:

- **A typed error is never an empty result.**
- **Truncation is never silent.**

## Decision

Every property the OS reports is `Option<T>`. `None` means "the OS did not
report it." `Some(false)` means "the OS reported false." **There is no default
value anywhere in the node model.**

## Alternatives considered

None recorded.

## Consequences

**Cost.**

Verbose. `#[serde(skip_serializing_if)]` is **not** used — absent keys would
reintroduce exactly the defaulting ambiguity this decision removes.
