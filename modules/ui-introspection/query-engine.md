---
name: query-engine
description: CSS-like selector parsing and evaluation.
status: drafted
last-updated: 2026-10-01
---

# Module: query-engine

## Responsibility
Parses and compiles CSS-like selectors (e.g., `button[name='Save']`) into an evaluation plan.
Evaluates these plans against the UI tree to find matching elements.

## Exact Stack
- `logos` (v0.14+) — Fast lexing for the selector grammar.
- `nom` (v7.0+) — Combinator-based parsing for the AST.

## Why this shape
- **Compiled Selectors:** To avoid re-parsing strings in hot loops (e.g., `find_element` called 10x per second), the module compiles selectors into a `CompiledSelector` (an AST).
- **Phase-Based Evaluation:** Instead of a naive recursive search, it uses a multi-phase matching algorithm:
    1. **Candidate Generation:** Find all nodes matching the first segment of the selector.
    2. **Relationship Narrowing:** Filter candidates by checking for `Child` (`>`) or `Descendant` (space) relationships to previous matches.
    3. **Index Filtering:** Apply `:nth(n)` filters as the final step.
- **Integration with Pruning:** The evaluator is designed to run *during* the pruning stage. If a `find_element` query is active, the pruner can keep nodes that match the query even if they would otherwise be pruned as redundant.

## Connections
- Consumes: `node-arena` (Reads nodes to evaluate matches).
- Consumes: `normalizer` (Uses normalized roles for matching).
- Produces: A list of matching `NodeId`s for the caller.

# Excluded
- Does not implement full CSS specification (only a focused subset: roles, attributes, combinators, and indices).
- Does not handle the actual traversal (delegated to `tree-walker` or the `backend` native path).

# Implementation Notes
- **Grammar:** Supports `role`, `[attr=value]`, `[attr^=value]`, `[attr*=value]`, `[attr$=value]`, `>`, ` `, and `:nth(n)`.
- **Parser Tests:** Priority is given to parser tests over evaluator tests to ensure the grammar is strictly followed before implementation.
- **Native Fast-Path:** The `CompiledSelector` is passed to the `backend-trait`'s `find()` method, allowing backends (like Windows UIA) to use native, high-speed subtree searches.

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
