# 0005: Id-graph wire format, not nested subtrees

- Status: accepted
- Date: 2026-10-24

## Context

_Settled by: payload size and diffability._

Two reasons, both load-bearing:

1. **Size.** A pruned parent does not re-serialize its children, and no subtree
   is ever duplicated.
2. **Diffability.** Diffing two snapshots becomes a set operation over ids
   instead of a tree comparison.

## Decision

Nodes serialize as a **flat array**, with children referenced by id.

## Alternatives considered

None recorded.

## Consequences

**Cost.**

Less pleasant to read by hand. `jq` handles it; the CLI has a `--pretty` mode
that reconstructs a tree for humans.
