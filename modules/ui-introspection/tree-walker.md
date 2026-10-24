---
name: tree-walker
description: Bounded depth-first traversal of the UI tree.
status: drafted
last-updated: 2026-10-01
---

# Module: tree-walker

## Responsibility
Traverses the UI tree from a root `NodeRef` based on a `TreeBudget`.
Produces a `WalkReport` and a raw list of visited nodes.

## Exact Stack
- `std::collections::VecDeque` (Standard Library)
- `std::time::Instant` (Standard Library)

## Why this shape
- **Iterative Traversal:** To prevent stack overflows from deep or pathological OS trees, the walk is implemented using an explicit heap-allocated stack (`Vec`) rather than recursion.
- **Strict Budget Enforcement:** In each iteration, the walker checks the `TreeBudget` (max nodes, max depth, and wall-clock deadline). If any limit is hit, the walk stops immediately and marks the `WalkReport` as `truncated: true`.
- **Zero-Allocation Visitor:** Uses a closure-based visitor pattern to push discovered nodes into the `node-arena` on the fly, avoiding the need to allocate a temporary `Vec` for the entire tree.
- **Latency-First:** By checking the deadline per level of the tree, it ensures that a hung accessibility provider doesn't block the agent's perception loop indefinitely.

## Connections
- Consumes: `backend-trait` (Uses `children()` and `properties()`).
- Consumes: `error-system` (Returns `IntrospectionError` on fatal failures).
- Produces: `WalkReport` and raw node data for `node-arena`.

# Excluded
- Does not handle pruning or normalization (delegated to `pruner` and `normalizer`).
- Does not assign stable `NodeId`s (delegated to `node-arena` and `addresser`).

# Implementation Notes
- **Depth Tracking:** Each stack frame stores the current depth to enforce `max_depth`.
- **Cutoff Reasons:** The `WalkReport` explicitly distinguishes between `NodeLimit`, `DepthLimit`, and `Deadline` cutoffs.
- **Budget Check Interval:** For performance, the wall-clock deadline is checked once per tree level rather than once per node.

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
