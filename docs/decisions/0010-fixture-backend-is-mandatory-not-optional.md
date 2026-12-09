# 0010: Fixture backend is mandatory, not optional

- Status: accepted
- Date: 2026-10-24

## Context

_Settled by: the same reason as D9._

Without it there is no way to test stages 2–8 in CI, and a crate testable only
by staring at a screen **will rot** — the bugs it accumulates will be the ones
that only appear on someone else's desktop, once, unreproducibly.

It also makes the engine gate genuinely deferrable: the spike can be
time-boxed properly because the crate does not depend on it.

## Decision

`backend/fixture.rs` ships synthetic trees and implements `UiBackend`. It is
part of the deliverable, not a test convenience to add later.

## Alternatives considered

None recorded.

## Consequences

_Not recorded._
