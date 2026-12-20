# 0028: Durable project notes live in docs

- Status: accepted
- Date: 2026-12-09

## Context

The project kept a separate private folder for working notes, handoffs,
journals, messages, and task records. That folder duplicated facts already in
`docs/`, drifted from the code, and mixed durable history with transient
coordination. It was also never committed, so it did not survive a clone.

## Decision

Durable project memory lives in `docs/`:

- decisions in [`decisions/`](README.md),
- chronology in [`../history.md`](../agent-docs/investigations/history.md),
- current state and open work in [`../status.md`](../status.md),
- file purposes in [`../code-map.md`](../agent-docs/reference/code-map.md).

The separate working-notes folder is summarized into those pages and removed.
Transient coordination does not need a persistent store.

## Alternatives considered

- **Keep the separate folder and mirror the durable parts into docs.**
  Rejected: two copies of the same fact drift, and the stale copy is the one a
  reader finds first.
- **Delete the notes without summarizing them.** Rejected: the chronology,
  rejected approaches, and open work are useful evidence.

## Consequences

- `docs/` is the only documentation home.
- A change that needs a record updates `docs/` in the same change.
- Commit messages describe what changed; they do not replace a record.
- No private notes folder is required for the project to be understood.
