# 0012: Engine pinned with an exact `=` version

- Status: accepted
- Date: 2026-10-24

## Context

_Settled by: 0.x semver._

**0.x makes `^` unsafe**: in a 0.x series, `0.15 → 0.16` is a breaking change by
semver convention. A caret range on a 0.x crate is not "patch-level updates only"
as people assume — it is "any minor bump, which is breaking."

"Latest" on such a crate is a build-time accident waiting to happen.

`default-features = false` because `default = ["cli"]` ships a CLI binary that a
library consumer has no use for.

## Decision

If the candidate engine is adopted, pin it exactly:

```toml
xa11y = { version = "=0.15.1", default-features = false }
```

And re-audit the licence at that exact version.

## Alternatives considered

None recorded.

## Consequences

_Not recorded._
