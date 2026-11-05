---
module: backend-trait
status: drafted
consumes: [error-system]
produces: [ui-backend, ui-action-backend]
last-updated: 2026-11-03 (adds the read/write seam split: UiBackend stays read-only, UiActionBackend carries actions)
---

# Module: backend-trait

## Responsibility
Defines the two traits that separate OS abstraction from the pipeline:

- **`UiBackend`** — read-only: `desktop_root`, `children`, `properties`,
  optional `find`. No verb that mutates anything.
- **`UiActionBackend`** — actions: `actions(node)` and
  `invoke(node, action, args)`. Implemented only by backends that can act.

They are two traits, not one with a feature flag. A backend that cannot act
simply does not implement the second; a read-only build cannot reach an action
method at all.

## Exact Stack
- `std::sync::Arc` / `std::sync::RwLock` (standard library)
- `thiserror` 1.0.x — typed errors, workspace baseline
- `serde` 1.0 — `ActionDescriptor` serialization for the MCP schema

## Why this shape
- **Provider pattern.** The pipeline depends on "what" (platform-agnostic data),
  not "how" (native FFI), so it is testable headlessly.
- **Handle-based identity.** `NodeRef` carries a platform-agnostic handle, not a
  raw FFI pointer, so a stale OS object is an error rather than a crash.
- **Read-only is enforceable.** `UiBackend` has no action verb; the
  `r01_public_surface` scan and a trait-level test both hold. Actions live
  behind `UiActionBackend` and the gate.
- **Optional fast path.** `find()` stays opt-in; a backend without it falls back
  to walk-and-filter (R10.3).

## Trait methods

```text
// read
desktop_root() -> Result<NodeRef>
children(node: NodeRef) -> Result<Vec<NodeRef>>
properties(node: NodeRef) -> Result<RawNode>
find(selector: &CompiledSelector) -> Result<Option<Vec<NodeRef>>>   // optional

// action (separate trait)
actions(node: NodeRef) -> Result<Vec<ActionDescriptor>>
invoke(node: NodeRef, action: &str, args: &ActionArgs) -> Result<ActionResult>
```

`ActionDescriptor` carries `{id, name, args_schema, destructive}`. `id` is the
backend's nativeaction name (`click`, `press`, `set_text`, `focus`, `toggle`);
`name` is the human label shown on a consent card. `destructive` is a hint for
the UI, never a policy decision.

`ActionResult` is `{method: "atspi" | "virtual_input", latency_ms}`. A backend
that cannot act returns `ActionNotOffered`, not an empty success.

## Connections
- Consumes: `error-system` (`IntrospectionError`, `NodeError`).
- Produces: `ui-backend` (implemented by `backend-win`, `backend-linux`,
  `backend-macos`, `backend-fixture`) and `ui-action-backend` (implemented by
  `backend-linux` in v1; Windows UIA and macOS AX are follow-ups).

## Excluded
- Does not implement native FFI (delegated to the backends).
- Does not build the tree (delegated to `tree-walker`).
- Does not decide whether an action is allowed. Policy is `fs-permission-gate`.
- Does not inject pointer events. A backend that has no native action reports
  `ActionNotOffered`; `virtual-input` is the fallback, chosen by `ui-action`.
- Does not retry. A stale node is surfaced; the caller re-reads.

## Implementation Notes
- **`NodeRef`** wraps a `u64` or `String` handle. The Linux backend derives it
  from the stable AT-SPI path, not the bus address alone.
- **`RawNode`** holds raw properties (role, name, bounds, state) before
  normalization; it is never serialized to the agent.
- **Object safety.** Both traits are used as `Arc<dyn …>`; no generic methods,
  no `impl Trait` in argument position.
- **The action trait is additive.** Existing read-only backends keep compiling;
  the daemon selects action capability at startup and `doctor` reports it.
