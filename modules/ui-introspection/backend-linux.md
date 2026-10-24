---
name: backend-linux
description: Linux AT-SPI2 / D-Bus implementation of the backend trait.
status: prototype
last-updated: 2026-10-02
---

# Module: backend-linux

## Responsibility
Implements `UiBackend` for Linux.
Supports X11 and Wayland (including Hyprland). Handles D-Bus communication with the accessibility bus.

## Code reality

| | |
|---|---|
| Code | [`crates/backend-linux/`](../../crates/backend-linux/) |
| Contract | [`CONTEXT.md`](../../crates/backend-linux/CONTEXT.md) |
| Binary | `atspi-tree` |
| Builds | ✅ verified 2026-10-02 (`cargo check -p backend-linux`) |
| Automated tests | ❌ none — verification is a manual walk on a live session |

This module is a **prototype, not the finished backend**. What exists: bus
connection, application enumeration, recursive tree walk, JSON dump. What does
not: any `UiBackend` impl, core `NodeRef`/`RawNode` types, budgeted walking,
role normalization, cache-first reads, typed error mapping. The gap is listed in
the crate's `CONTEXT.md`; the honest summary is that it proves AT-SPI2 can be
driven directly, and nothing more.

## Exact Stack
- `atspi = "0.30"` — pure-Rust AT-SPI2 over `zbus`. MSRV 1.77.2, Apache-2.0 OR MIT.
- `tokio = "1"` — async runtime. Currently only the runtime; the walk is sequential.
- `serde` / `serde_json` — dump format.

The module card originally called for `zbus` directly. `atspi` bundles it, so
the direct `zbus` dependency is redundant — one crate owns the protocol
definitions and we inherit them.

> Version ranges here are **not** policy-compliant yet: `atspi` is 0.x and
> carries a caret where D12 requires `=`. Recorded as an open item in the crate's
> `CONTEXT.md` rather than fixed silently during a file move. Audit: §3 of
> [`docs/dependencies.md`](../../docs/dependencies.md).

## Why this shape
- **Async Snapshotting:** To avoid the latency of sequential D-Bus calls, this module uses `zbus` and `tokio` to fetch node properties concurrently.
- **Cache-First Discovery:** Leverages `org.a11y.atspi.Cache.GetItems` to retrieve the bulk of the tree structure in a single round-trip, enriching only the matched/final nodes with live calls.
- **Staleness Resilience:** Maps D-Bus `UnknownObject` and `ServiceUnknown` errors to `IntrospectionError::ElementStale`, triggering a re-walk rather than a crash.
- **Compositor Agnostic:** Relies on AT-SPI2's abstraction over the windowing system. To ensure Hyprland/Wayland coverage, it focuses on the accessibility bus rather than compositor-specific APIs.

**Measured 2026-10-02, against a real session:** the prototype resolves
`zbus 5.12.0` and makes one blocking D-Bus round-trip per node property. The
"async snapshotting" and "cache-first" goals above are therefore **unimplemented,
not merely unproven** — a large AT-SPI tree is currently an N-round-trip serial
walk, and the 500 ms target for `get_ui_tree` is not met by this code. Treat
those two bullets as the work, not as the design.

## Connections
- Consumes: `backend-trait` (Implements `UiBackend`).
- Consumes: `error-system` (Maps D-Bus errors to `IntrospectionError`).
- Produces: `NodeRef` (via D-Bus object path).

Both connections are **declared, not implemented** — the trait and the error
system have no code. The crate currently depends on nothing in this workspace,
which is why it builds and runs on its own.

# Excluded
- Does not implement input simulation (e.g., `libei`).
- Does not handle coordinate normalization (delegated to `coords.rs` in the core).
- Does not read text values or bounding rectangles — both are deliberately
  untouched until D14 (secrets in snapshots) is resolved. The walk collects role,
  name, description and states only.

# Implementation Notes
- **Bus Address:** Must resolve `$AT_SPI_BUS_ADDRESS` to find the accessibility bus, as it is separate from the session bus.
- **Tolerant Role Parsing:** Uses `u32` for roles initially to prevent deserialization failures when encountering new, unknown AT-SPI roles.
- **Wayland Focus Detection:** Iterates through registered applications to identify the currently `ACTIVE` top-level frame.

## Implementation Notes — prototype behaviour, measured
- **Cycle guard:** the walk keeps a visited set of `(bus_name, object_path)`.
  Necessary, not optional — some apps expose one accessible object through
  several child references, and an unguarded walk does not terminate.
- **Errors are swallowed.** Every property read is `.ok()` /
  `unwrap_or_default()`. Fine for a dump tool; **incompatible with D7** and it
  must go when the `UiBackend` impl is written.
- **Node ordering is not source order.** `remaining_children.pop()` walks
  children in reverse. Harmless for a dump, wrong for anything that assigns
  structural ids, which must be reproducible.