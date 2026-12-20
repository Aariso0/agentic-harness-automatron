# 0007: Typed errors, never empty results

- Status: accepted
- Date: 2026-10-24

## Context

_Settled by: failure indistinguishability._

A caller that cannot distinguish "extraction failed" from "there is nothing
there" will conclude the screen is empty — and then either do nothing, or do
something unpredictable.

There is no partial credit here: a caller that guesses wrong is *more* likely to
be dangerously wrong than one that got an explicit error.

## Decision

Every failure is a distinct typed variant. An empty success is never a way to
report failure.

## Alternatives considered

None recorded.

## Consequences

**Cost.**

More error variants to carry. Worth it — this is the single highest-leverage
safety property in the crate.
