---
name: pruner
description: Noise reduction for the accessibility tree.
status: drafted
last-updated: 2026-10-01
---

# Module: pruner

## Responsibility
Reduces the raw UI tree to a minimal "semantic" tree.
Eliminates layout noise and non-actionable nodes to minimize agent token cost.

## Exact Stack
- `std::collections::HashSet` (Standard Library)

## Why this shape
- **Lossless Addressing:** Pruning is performed *after* initial ID assignment. If a parent is pruned, the children are "hoisted" (their parent pointer is updated to the nearest non-pruned ancestor), ensuring that `NodeId`s remain stable across snapshots.
- **Semantic-First Filtering:** Implements a tiered pruning strategy:
    1. **Degenerate Bounds:** Nodes with zero area or those entirely outside the viewport (beyond tolerance) are removed.
    2. **Redundant Containers:** Generic roles (`Role::Generic`, `Role::Group`) with no name, no state, and exactly one child are hoisted.
    3. **Invisible Subtrees:** Nodes marked as hidden/collapsed by the OS are excluded unless they are referenced as a label for another node.
- **Token Optimization:** Every node removed directly reduces the payload size, which is the single biggest lever for reducing LLM context costs.

## Connections
- Consumes: `normalizer` (Processes normalized nodes).
- Produces: A pruned, semantic tree for the `addresser` and `encoder`.

# Excluded
- Does not calculate the bounding boxes (delegated to the `backend`).
- Does not determine the role (delegated to the `normalizer`).

# Implementation Notes
- **Hoisting Logic:** When a node is pruned, its children are re-linked to the node's parent. This is performed recursively until a semantic node is found.
- **Off-Screen Tolerance:** Implements a configurable `max_off_screen` pixel tolerance to avoid pruning nodes that are partially clipped by the window edge.
- **Hidden-but-Referenced:** Maintains a "referenced" set. If a node is hidden but provides the name for a visible node (via `aria-labelledby` equivalent), it is preserved as a metadata node.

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
