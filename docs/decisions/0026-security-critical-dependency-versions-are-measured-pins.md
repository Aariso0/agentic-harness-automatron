# 0026: Security-critical dependency versions are measured pins

- Status: accepted
- Date: 2026-10-20

## Context

`rullama-permission` 0.12.0 and `thiserror` 1.0.x are older than the latest
published majors. Both look like ordinary outdated dependencies and invite a
routine bump. They are not ordinary: the absolute permission floor was measured
against `rullama-permission` 0.12.0, including the gap that
`is_credential_material` exists to close.

## Decision

Hold `rullama-permission` at `0.12.0` and the direct `thiserror` at `1.0.x`.
Bumping either is a cross-module security change, not a dependency update.

## Alternatives considered

- **Bump to gain newer APIs.** Rejected: the floor's behaviour was measured
  against 0.12.0, and a bump invalidates that measurement.

## Consequences

- A bump requires re-measuring the floor and re-running the module-card
  conformance tests.
- Never infer a security property from a dependency's name or version; measure
  it.
- `rmcp` pulls `thiserror` 2.0 transitively. That is a dependency-tree fact and
  does not change the direct pin.
