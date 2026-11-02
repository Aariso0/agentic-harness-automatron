---
name: backend-trait
description: Defines the UiBackend trait and core types for OS abstraction.
status: drafted
last-updated: 2026-10-01
---

# Module: backend-trait

## Responsibility
Defines the `UiBackend` trait, `NodeRef`, and `RawNode`. 
Acts as the strict boundary between the spanning-tree logic and the OS.

## Exact Stack
- `std::sync::Arc` / `std::sync::RwLock` (standard library)

## Why this shape
- **Provider Pattern:** Separates the "what" (platform-agnostic data) from the "how" (native FFI), allowing the spanning-tree logic to be tested headlessly.
- **Handle-Based Identity:** `NodeRef` contains a platform-agnostic handle rather than a raw FFI pointer. This prevents crashes from stale OS objects and memory leaks across FFI boundaries.
- **Read-Only Enforcement:** The trait strictly excludes action verbs (no `.click()`, `.type()`). This ensures that a "read" operation cannot accidentally trigger an "act" operation, maintaining the security boundary.
- **Optional Fast-Path:** Includes a `find()` method that backends can implement using native subtree searches (e.g., UIA `FindAll`), reducing FFI crossings from $O(N)$ to $O(1)$.

## Connections
- Consumes: `error-system` (returns `IntrospectionError`).
- Produces: `UiBackend` trait (implemented by `backend-win`, `backend-linux`, `backend-macos`, `backend-fixture`).

# Excluded
- Does not implement any native FFI (delegated to specific backends).
- Does not handle the tree-building logic (delegated to `tree-walker`).

# Implementation Notes
- **`NodeRef`**: A wrapper around a `u64` or `String` handle.
- **`RawNode`**: A simple struct containing raw properties (role, name, bounds, state) before normalization.
- **Trait Methods**:
    - `desktop_root() -> Result<NodeRef>`
    - `children(node: NodeRef) -> Result<Vec<NodeRef>>`
    - `properties(node: NodeRef) -> Result<RawNode>`
    - `find(selector: &CompiledSelector) -> Result<Option<Vec<NodeRef>>>` (Optional fast-path).

## Exact Stack
(Pinned versions)

## Why this shape
(Reasoning)

## Connections
- Consumes: 
- Produces: 

# Excluded
(What this module does NOT do)

# Implementation Notes
(Details)
