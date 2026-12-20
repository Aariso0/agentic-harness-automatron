---
name: error-system
description: Unified typed errors for the introspection pipeline.
status: implemented
last-updated: 2026-11-03
---

# Module: error-system

## Responsibility
Defines the `IntrospectionError` enum.
Ensures that failures (e.g., backend timeouts, permission denials) are never reported as empty results.

## Exact Stack
- `thiserror` (v2.0.x)

## Why this shape
- **Typed Enums:** Essential for the agent to distinguish between "The screen is empty" (Success, 0 nodes) and "The backend is dead" (Error, `BackendUnavailable`).
- **Opaque Wrapping:** 3rd-party errors (e.g., D-Bus or COM errors) are wrapped in `Box<dyn Error>` to prevent leaking implementation dependencies into the public API.
- **Commercial Safety:** Uses `thiserror` (MIT/Apache 2.0), ensuring no license risk.

## Connections
- Produces: `IntrospectionError` (Consumed by every other module).
- **Lives in a shared leaf crate, `crates/ui-introspection-error`**, so both the
  core and `backend-trait` can depend on it without the backends depending on the
  core (which would invert the layering). The core re-exports it from
  `crates/ui-introspection/src/error.rs` and adds `From` conversions for its own
  error types.

# Excluded
- Does not handle logging or telemetry (left to the server/CLI shells).
- Does not provide recovery logic (only reports the failure).
- Does not define the wire JSON shape. `docs/api/protocol.md` §6 fixes the codes; the
  transport shell assembles `{code,message,retryable,detail}` from the `code()`
  and `retryable()` accessors. The shared crate stays free of `serde`.

# Implementation Notes
- **Error Variants** (`IntrospectionError`):
    - `BackendUnavailable`: The accessibility bus or COM server is not responding.
    - `PermissionDenied`: Missing Accessibility or Screen Recording grants.
    - `Timeout`: A backend call exceeded the deadline.
    - `UnsupportedPlatform`: OS not supported.
    - `BudgetExceeded`: Node count or depth limit hit.
    - `ElementStale`: A structural target no longer exists on the live tree.
    - `InvalidQuery`: Selector syntax error (carries `span` / `near`).
    - `InvalidArgument`: A well-formed parameter of the wrong value.
    - `Internal`: Opaque wrapper for unexpected 3rd-party errors.
- **Accessors:** `code() -> &'static str` and `retryable() -> bool`, matching the
  `docs/api/protocol.md` §6 table exactly. Nine codes.
- **Conversions:** `backend-trait` maps its `NodeError` into `IntrospectionError`;
  the core maps `AddressError`, `UnknownRoleError`, and `EncodeError` into it
  (all via `Internal`, preserving detail).

## Exact Stack
- `thiserror` (workspace, `2.0` → resolves `2.0.21`) — the only dependency.

## Why this shape
- **Typed enums:** essential for the caller to distinguish "the screen is empty"
  (success, 0 nodes) from "the backend is dead" (`BackendUnavailable`) — D7, R5.1.
- **Leaf crate:** shared without inverting the core↔backend layering; the
  error type depends on neither the core nor a backend, so the seam holds.
- **Commercial safety:** `thiserror` is MIT OR Apache-2.0.

## Connections
- Consumes: nothing (a leaf).
- Produces: `IntrospectionError` (consumed by every other module).

# Excluded
- Logging/telemetry and recovery logic — see above.
- Wire serialization — the server's job.

# Implementation Notes
- **Conformance:** `crates/ui-introspection/tests/conformance/r05_failure_semantics.rs`
  (R5.1 typed-error-vs-empty, the nine-code table, `ElementStale`, and R9.4's
  `InvalidQuery` detail).
- **Existing core error types** (`AddressError`, `UnknownRoleError`,
  `EncodeError`) remain where they are and roll up via `From`; they were not
  collapsed into `IntrospectionError`.
