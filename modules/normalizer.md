---
name: normalizer
description: OS-specific role mapping to unified Role enum.
status: drafted
last-updated: 2026-10-01
---

# Module: normalizer

## Responsibility
Maps raw OS roles from `RawNode` to the project's unified `Role` enum.
Ensures that an unrecognized OS role maps to `Role::Generic` (plus a warning) rather than being dropped.

## Exact Stack
- `std::collections::HashMap` (Standard Library)
- `lazy_static` or `once_cell` — For efficient, read-only mapping tables.

## Why this shape
- **Data-Driven Mapping:** Uses separate lookup tables per platform (Windows, Linux, macOS) so that adding a new OS or updating a role mapping is a data edit rather than a logic change.
- **Strictness Rule:** Follows the "No Silent Omission" rule. If a role is not in the table, it is mapped to `Role::Generic`. This ensures the agent knows *something* is there, even if its specific purpose is unknown.
- **Abstraction Layer:** By collapsing similar platform roles (e.g., `AXTextField` and `AXSecureTextField` both become `Role::TextField`), it simplifies the agent's reasoning logic and makes selectors OS-independent.

## Connections
- Consumes: `node-arena` (Processes nodes in the arena).
- Produces: Normalized `Node` objects for the `pruner`.

# Excluded
- Does not handle coordinate normalization (delegated to `coords.rs`).
- Does not filter out nodes (delegated to `pruner`).

# Implementation Notes
- **Table Structure:** Tables are stored as `HashMap<RawRole, Role>`.
- **Fallbacks:** Implements a tiered fallback: `Specific Role` $\rightarrow$ `Category Role` $\rightarrow$ `Role::Generic`.
- **Warning System:** Emits a warning when a role maps to `Generic` to help developers identify missing mappings in the tables.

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
