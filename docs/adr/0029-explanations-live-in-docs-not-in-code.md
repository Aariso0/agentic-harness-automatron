# 0029: Explanations live in docs, not in code

- Status: accepted
- Date: 2026-12-09

## Context

The source carried a large body of explanatory comments and Rustdoc: design
rationale, invariants, rejected approaches, and file purpose. The same facts
also live in `docs/`, the module cards, and the decision records. Two copies
drift, and the copy inside the code is the one that goes stale silently because
nothing checks it.

The project rule is that code carries no explanatory comments and that
documentation lives in `docs/`. Applying that rule to this tree required
removing comments written by the repository owner while leaving comments by
other authors and functional directives in place.

## Decision

Explanatory comments and Rustdoc are not written in source files. Their content
belongs in `docs/`, primarily [`../code-map.md`](../agent-docs/reference/code-map.md) for file
purpose and the decision records for rationale.

Functional exceptions remain: shebangs, encoding and pragma lines, license
headers, and linter or formatter directives.

The `#![deny(missing_docs)]` lint in `crates/mcp-host` is removed. It required
Rustdoc on every public item, which directly contradicts this rule.

## Alternatives considered

- **Keep Rustdoc and exempt it from the rule.** Rejected: it recreates the
  duplicate source of truth the rule exists to remove.
- **Keep `deny(missing_docs)` and keep the Rustdoc.** Rejected for the same
  reason; one of the two rules has to give, and the documentation rule is the
  project-wide one.
- **Strip comments from every author.** Rejected: comments by other authors
  are their work, and removing them would erase context the project did not
  write.

## Consequences

- A reader learns file purpose from [`../code-map.md`](../agent-docs/reference/code-map.md) and
  rationale from the decision records.
- Public Rust items in `crates/mcp-host` no longer require Rustdoc.
- Comments by other authors and functional directives remain in the tree.
- A new source file must be added to the code map when it needs explanation.
