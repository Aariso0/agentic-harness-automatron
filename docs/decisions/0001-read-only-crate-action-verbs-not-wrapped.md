# 0001: Read-only crate, action verbs not wrapped

- Status: accepted
- Date: 2026-10-24

## Context

_Settled by: safety._

Read-only here is a **safety property, not an API preference**.

The caller's emergency stop works by clearing its queued actions. An action
issued from the read path sits **outside that queue** — so the emergency stop
would not stop it. This crate is the read half of a perception-action loop and
nothing else; input injection belongs to a separate component that owns action
sequencing, batching, and the stop.

A read-only crate that can click is not a read-only crate.

## Decision

The `UiBackend` trait and the crate's public API expose **reads only**. No
method clicks, types, moves a pointer, sends a key, or otherwise mutates screen
state — not behind a feature flag, not "for internal use."

The candidate engine ships `press`, `type_text`, `set_value`, `toggle`, and
friends. That capability is **not wrapped**.

## Alternatives considered

None recorded.

## Consequences

**How it is enforced.**

Structurally, not by convention: the trait has no mutating methods, so the
capability cannot be reached through it. A review checklist item, not a comment.

**What would change our mind.**

Nothing within this crate's scope. If a future requirement needs to mutate
screen state, it belongs in a different crate with its own gate and its own stop.
