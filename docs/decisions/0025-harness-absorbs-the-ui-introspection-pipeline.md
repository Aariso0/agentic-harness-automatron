# 0025: Harness absorbs the ui-introspection pipeline

- Status: accepted
- Date: 2026-10-22

## Context

The harness card planned to build UI introspection on the third-party `xa11y`
crate. A separate repository already implemented the same idea from scratch: a
read-only spanning-tree extractor with `get_ui_tree` and `find_element`, a
typed-error vocabulary, a deterministic fixture backend, and a wire schema.

Keeping two implementations would duplicate the contract and split the
maintenance. Vendoring or submoduling the second repository would preserve a
boundary the product does not need.

## Decision

Build the harness's UI-introspection capability from the existing pipeline and
dissolve the source repository into this workspace. No folder named
`ui-introspection-module` remains, and the pipeline is not vendored or added as
a submodule.

## Alternatives considered

- **Adopt `xa11y` as planned.** Rejected: it was a plan, not an implementation,
  and it did not carry the required wire contract or typed-error discipline.
- **Vendor the second repository.** Rejected: a vendored copy drifts.
- **Add it as a submodule.** Rejected: it keeps a repository boundary that the
  workspace does not need.

## Consequences

- The workspace gains the pipeline, backend seam, shared wire types, MCP
  server, and gateway as members.
- The UI module cards are grouped under `modules/ui-introspection/`.
- The `xa11y` row in the harness card is superseded.
- The existing security, permission, and audit boundaries stay in the harness
  root; the pipeline does not own them.
