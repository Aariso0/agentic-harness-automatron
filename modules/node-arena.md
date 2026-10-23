---
name: node-arena
description: Management of NodeId assignment and flat graph storage.
status: drafted
last-updated: 2026-10-01
---

# Module: node-arena

## Responsibility
Manages the storage of nodes discovered during a walk.
Assigns temporary, sequential IDs to nodes to build the flat graph structure.

## Exact Stack
- `std::vec::Vec` (Standard Library)
- `std::collections::HashMap` (Standard Library)

## Why this shape
- **Contiguous Memory:** Uses a `Vec` as an arena for `Node` storage. This provides $O(1)$ access by index and maximizes cache locality, which is critical when the `pruner` and `encoder` iterate over thousands of nodes.
- **Index-Based Addressing:** Uses `usize` indices as temporary IDs. This bypasses the need for complex pointer management and allows the `tree-walker` to simply "push" nodes into the arena.
- **Flat Graph Representation:** Instead of a nested tree of `Box<Node>`, it stores nodes in a flat list where children are referenced by their indices. This makes the tree trivially serializable and diffable.
- **Allocation Efficiency:** Pre-allocates capacity based on the `TreeBudget.max_nodes` to avoid re-allocations during the critical walk path.

## Connections
- Consumes: `tree-walker` (Receives nodes during the walk).
- Produces: Flat node list for `normalizer`, `pruner`, and `addresser`.

# Excluded
- Does not generate the final stable `NodeId` (delegated to `addresser`).
- Does not perform any property normalization.

# Implementation Notes
- **Arena Layout:** Stores a `Vec<RawNode>` where the index in the vector serves as the temporary ID.
- **Indexing:** Maps `NodeRef` (from the backend) to the arena index using a temporary `HashMap` during the walk.
- **Clearance:** The arena is cleared and reused for every new `get_ui_tree` call.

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
