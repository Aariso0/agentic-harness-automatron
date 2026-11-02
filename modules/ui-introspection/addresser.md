---
name: addresser
description: Synthesis of stable NodeIds for checkpoints and diffs.
status: implemented
last-updated: 2026-10-19
code: crates/ui-introspection/src/tree/address.rs
contract: crates/ui-introspection/src/tree/CONTEXT.md
tests: crates/ui-introspection/tests/conformance/r06_addressing.rs
---

# Module: addresser

## Responsibility
Synthesizes a stable `NodeId` for every node in the pruned tree.
Enables "checkpoints" (verifying if a specific element is still there) and delta-encoding (diffs) between snapshots.

## Exact Stack
- `std::collections::hash_map::DefaultHasher` (Standard Library)
- `std::hash::{Hash, Hasher}` (Standard Library)
- Permissive dependencies: `serde` (MIT/Apache-2.0), `thiserror` (MIT/Apache-2.0)
- Zero external I/O dependencies; zero copyleft or commercial risk.

## Why this shape
- **Composite Identity:** Uses a `(structural_path, content_hash)` tuple.
    - **Structural Path:** The sequence of indices from the root (e.g., `0.3.1.7`). Cheap and stable for small mutations.
    - **Content Hash:** A hash of `(Role, Name, Bounds, State)` computed via `DefaultHasher`. This disambiguates siblings and detects if a node at the same position has changed into a different element.
- **Pre-Pruning Assignment:** IDs are assigned *before* the `pruner` removes layout noise. This ensures that hoisting a parent doesn't shift the IDs of the children, maintaining stability across snapshots that differ only in pruning.
- **Fast Checkpoints:** Allows the agent to ask "is node `ID_X` still here?" by performing a targeted lookup of the hash and path, rather than a full tree re-walk.

## Connections
- Consumes: `node-arena` / `tree` (Accesses raw/spanning nodes via `AddressableNode`).
- Consumes: `normalizer` (Uses normalized `Role`s).
- Produces: Final `NodeId`s used by the `encoder`, query engine, and checkpoint validators.

# Excluded
- Does not store the nodes themselves (delegated to `node-arena` / `tree`).
- Does not perform the diffing calculation (delegated to the diffing stage / host application using these IDs).

# Implementation Notes
- **Location:** [`crates/ui-introspection/src/tree/address.rs`](../../crates/ui-introspection/src/tree/address.rs)
- **Stage Contract:** [`crates/ui-introspection/src/tree/CONTEXT.md`](../../crates/ui-introspection/src/tree/CONTEXT.md)
- **Conformance Test:** [`crates/ui-introspection/tests/conformance/r06_addressing.rs`](../../crates/ui-introspection/tests/conformance/r06_addressing.rs)
- **Symmetry:** The same hashing algorithm is used for both the baseline and the observation snapshots.
- **Stability Warning:** `NodeId`s are not stable across major tree mutations (e.g., inserting a node at the top of the tree shifts all paths below it). Recorded as documented constraint R6.5.
- **Fallback Logic:** If the chosen `backend` provides a genuinely stable OS-level handle (like UIA `RuntimeId`), the `addresser` can use that as the primary ID and the path/hash as a fallback.
