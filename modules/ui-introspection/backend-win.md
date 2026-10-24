---
name: backend-win
description: Windows UIA implementation of the backend trait.
status: drafted
last-updated: 2026-10-01
---

# Module: backend-win

## Responsibility
Implements `UiBackend` using Windows UI Automation (UIA).
Handles per-monitor DPI awareness and `RuntimeId` stability.

## Exact Stack
- `windows-rs` (v0.52+) — Primary Win32/COM bindings.
- `std::sync::mpsc` — To coordinate between the thread-safe `UiBackend` and the thread-pinned COM worker.

## Why this shape
- **Thread-Pinned Worker:** Since `IUIAutomation` objects are not `Send`/`Sync`, this module implements a worker-thread pattern. The public `UiBackend` implementation acts as a proxy, sending requests via channels to a dedicated COM thread.
- **Cache-First Extraction:** To avoid the $O(N)$ overhead of cross-process COM calls, it uses `IUIAutomationCacheRequest`. All required properties (Name, Bounds, Role) are fetched in a single round-trip.
- **`RuntimeId` as Identity:** Uses the `SAFEARRAY` of integers provided by UIA as the `NodeRef` handle. This is the most stable identifier on Windows and avoids holding raw COM pointers in the core.
- **Physical Pixel Precision:** Requires the binary to be marked as `PERMONITOR_V2` DPI-aware via manifest to ensure bounding rectangles are physically accurate across multiple monitors.

## Connections
- Consumes: `backend-trait` (Implements `UiBackend`).
- Consumes: `error-system` (Maps COM errors to `IntrospectionError`).
- Produces: `NodeRef` (via `RuntimeId`).

# Excluded
- Does not perform any input actions (strictly read-only).
- Does not handle the tree-building budget (delegated to `tree-walker`).

# Implementation Notes
- **COM Initialization:** The worker thread must call `CoInitializeEx` with `COINIT_MULTITHREADED`.
- **Virtual Screen Coordinates:** Bounding rectangles are mapped to the virtual screen space, ensuring accuracy in multi-monitor setups.
- **DPI Verification:** A `doctor` check will verify that `GetDpiForWindow` matches the reported `CoordSpace.scale`.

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
