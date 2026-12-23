# 0016: Platform engines get their own crates, outside the core

- Status: accepted
- Date: 2026-10-24

## Context

_Settled by: D9._

1. **D9 requires it.** The core's only dependencies are `serde`, `serde_json` and
   `thiserror`. Any adapter that talks to a platform API needs a transport and an
   async runtime — so it cannot live in the core. Keeping the engine in the
   backend crate is what makes "the core has no I/O dependencies" a fact about
   the dependency graph rather than an intention.
2. **`cfg` cannot be contained inside the core.** The alternative — `backend/linux.rs`
   behind `cfg(unix)` in the core crate — was the shape the README originally
   drew. It would put `atspi` in the core's manifest, which breaks rule 1, and it
   would make every platform's build environment a prerequisite for testing the
   other two.
3. **The adapter is replaceable in isolation.** Swapping the Linux engine touches
   one crate and its card. Stages 2–8 are untouched, which is what D2 bought.

## Decision

A platform backend is its own workspace crate. It holds that platform's engine
dependency and the adapter code, and the core never sees it.

```
crates/backend-linux/   ← atspi, tokio, serde_json
crates/ui-introspection/                 ← serde, serde_json, thiserror. Nothing else.
```

The first such crate is real and builds:
[`crates/backend-linux`](../../crates/backend-linux/CONTEXT.md),
which walks the Linux AT-SPI2 accessibility bus and dumps a tree as JSON.

## Alternatives considered

None recorded.

## Consequences

**Cost, stated plainly.**

Four crates instead of three, and an extra workspace member per platform. The
adapter crate also needs its own conformance story, because a real accessibility
bus cannot be assumed on a CI machine — that is exactly what the fixture backend
is for, and it is why the adapter must eventually speak the core's trait rather
than its own node type.

**What this does *not* decide.**

**The engine gate is still open.** Adopting `atspi` for Linux is not the same
question as adopting `xa11y` for all three platforms, and this decision does not
answer it. What changed is that the **hybrid** option in
[`engine-gate.md`](../agent-docs/investigations/engine-gate.md) §5 is no longer hypothetical — one of the two
platform backends now has a working, permissively licensed, in-workspace
implementation to build on.

Measured while writing this (2026-10-02): `atspi 0.30.0` is `Apache-2.0 OR MIT`,
MSRV 1.77.2, and its full 102-package tree is clear of every non-permissive
licence. See [`dependencies.md`](../development/dependencies.md) §3.

**What would change our mind.**

Nothing about the crate boundary — it follows from D9. What could change is the
number of crates: if `xa11y` is adopted, the three platform crates disappear and
one engine crate takes their place. The boundary survives either way.
