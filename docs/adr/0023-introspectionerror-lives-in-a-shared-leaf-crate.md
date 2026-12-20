# 0023: IntrospectionError lives in a shared leaf crate

- Status: accepted
- Date: 2026-10-20

## Context

Every backend and the tree-walker need to return the same `IntrospectionError`.
`backend-trait` is a separate crate from the core `ui-introspection`, and the
error type has to be reachable from both without inverting the layering or
pulling serialization into every platform crate.

## Decision

`IntrospectionError` lives in the workspace leaf crate
`ui-introspection-error`, which depends only on `thiserror`. The core crate
re-exports it and adds `From` conversions for its own error types.
`backend-trait` depends on the leaf and converts its `NodeError` into
`IntrospectionError`.

## Alternatives considered

- **Keep the enum in the core and map backend errors at the boundary.**
  Rejected: every backend would either depend on the core or duplicate the type.
- **Put the enum in `backend-trait` and make the core depend on it.** Rejected:
  it inverts the layering and expands the core's dependency surface.

## Consequences

- The error vocabulary is shared without a cycle.
- The leaf has no `serde`; the wire shape stays the transport's job.
- A new error variant is a change to a shared crate and must be reviewed as
  such.
