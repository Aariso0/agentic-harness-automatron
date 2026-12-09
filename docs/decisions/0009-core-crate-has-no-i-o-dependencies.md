# 0009: Core crate has no I/O dependencies

- Status: accepted
- Date: 2026-10-24

## Context

_Settled by: testability._

Not stylistic. This is the only way to get CI coverage on a project whose entire
subject is a thing you cannot see in a test runner. Every one of the eight stages
is testable with **no display and no network** because of this rule.

The third line is the load-bearing one, and it was added after D16: the platform
engine dependency lives in its **own crate**, so the core never grows a `use
atspi;`. `cfg(target_os)` inside the core would have been the alternative, and it
is the thing this rule exists to prevent.

## Decision

`ui-introspection` (core) depends on nothing but `serde`, `serde_json`, and
`thiserror`. No transport, no socket, no CLI, no config-file crate.

```
ui-introspection-server        ──depends on──►  ui-introspection
ui-introspection-cli           ──depends on──►  ui-introspection
backend-linux                  ──depends on──►  (its own engine deps; nothing here)
ui-introspection               ──depends on──►  (nothing but serde, serde_json, thiserror)
```

## Alternatives considered

None recorded.

## Consequences

**Cost.**

The core cannot read its own configuration. It takes a `TreeBudget` and a
backend from its caller. That is correct — configuration is the caller's concern.
