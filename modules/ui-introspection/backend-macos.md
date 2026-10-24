---
name: backend-macos
description: macOS Accessibility implementation of the backend trait.
status: drafted
last-updated: 2026-10-01
---

# Module: backend-macos

## Responsibility
Implements `UiBackend` using macOS Accessibility (AX).
Handles top-left origin points and the "silent failure" permission model.

## Exact Stack
- `axuielement` (v0.9+) — Safe wrapper for Core Services Accessibility API.
- `core-foundation` — For CF-type management and memory safety.

## Why this shape
- **Explicit Trust Verification:** Because macOS Accessibility fails silently (returning `kAXErrorAPIDisabled` without a popup), this module implements a `verify_trust()` check at startup to ensure the process is trusted before attempting a walk.
- **Cycle-Aware Traversal:** To prevent stack overflows in the graph-like AX tree, it maintains a `HashSet` of visited `AXUIElementRef` pointers during the walk.
- **Coordinate Mapping:** Implements the Y-axis flip and Retina scale factor conversion to ensure consistency with the project's top-left origin `CoordSpace`.
- **Reference Stability:** Maps `AXUIElementRef` pointers to `NodeRef` handles, while gracefully handling `kAXErrorInvalidUIElement` by triggering a re-snapshot.

## Connections
- Consumes: `backend-trait` (Implements `UiBackend`).
- Consumes: `error-system` (Maps AXErrors to `IntrospectionError`).
- Produces: `NodeRef` (via `AXUIElementRef` pointer).

# Excluded
- Does not handle the "Screen Recording" permission prompt (left to the `doctor` tool).
- Does not implement input simulation.

# Implementation Notes
- **Memory Management:** Strictly follows the Core Foundation "Create/Copy vs Get" ownership rules to prevent memory leaks of `AXUIElement` objects.
- **Root Discovery:** Uses `AXUIElementCreateSystemWide()` to enter the desktop root.
- **Thread Safety:** Performed on background threads to avoid blocking the main application loop during large tree walks.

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
