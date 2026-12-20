# 0027: Root instruction files are byte-identical twins

- Status: accepted
- Date: 2026-10-20

## Context

The repository carries two root-level instruction files for different tools.
They serve the same purpose, and an edit to one can silently desynchronise the
other. A symlink would make the dependency visible in the filesystem but is not
accepted by every tool that reads the files.

## Decision

Keep two separate root instruction files and require them to be byte-identical.
Every edit to either file is applied to both, and the pair is checked with
`cmp` before a change is considered complete.

## Alternatives considered

- **Symlink the second path to the first.** Rejected: some tools do not follow
  the link.
- **Keep one file and delete the other.** Rejected: each tool expects its own
  path.

## Consequences

- Editing one file alone is a defect.
- The change checklist includes a byte comparison of the pair.
- The files are configuration, not project documentation; the documentation
  rules in [`../README.md`](../README.md) do not apply to them.
