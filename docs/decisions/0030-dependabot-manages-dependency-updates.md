# 0030: Dependabot manages dependency updates

- Status: accepted
- Date: 2026-12-09

## Context

The project has three Dependabot-supported dependency surfaces:

- the Cargo workspace and `Cargo.lock` at the repository root,
- `Virtual_Input/requirements.txt` for the Python input bridge,
- the GitHub Actions used by the Rust and CMake workflows.

Tracking updates by hand misses patch releases and security advisories. It also
gives no reviewable diff when a version does move.

The repository has deliberate version constraints that automation must not
silently override: `rullama-permission` is held at `0.12.0`, direct `thiserror`
is held at `1.0.x`, and `rmcp` and `atspi` are pinned exactly. A dependency bump
is not automatically a safe change here.

The CMake/Qt build has no Dependabot ecosystem, so Qt updates remain manual.

## Decision

Dependabot version updates are configured in
[`../../.github/dependabot.yml`](../../.github/dependabot.yml):

- `cargo` at `/`
- `pip` at `/Virtual_Input`
- `github-actions` at `/`

All three run weekly, Monday at 06:00 UTC, with an open pull-request limit of
five. Cargo patch updates, and pip and GitHub Actions minor and patch updates,
are grouped to keep review volume bounded. Cargo minor updates and all major
updates stay individual. Pull requests carry Dependabot's default `dependencies`
and ecosystem labels, plus an ecosystem commit prefix.

No auto-merge is configured. Every update goes through the normal pull-request
checks and review. Measured and exact pins are not ignored: a Dependabot pull
request is the visible prompt to re-measure before changing them.

Security updates are enabled in repository settings, not by this file. The
configuration does not disable them.

## Alternatives considered

- **No automation.** Rejected: updates and advisories would depend on someone
  remembering to check.
- **Renovate.** Rejected: Dependabot is native to GitHub, needs no extra app,
  and covers all three ecosystems here.
- **Daily updates.** Rejected: the dependency set is small and daily runs would
  produce more review noise than value.
- **One pull request per dependency.** Rejected: patch-level churn would
  dominate the review queue.
- **Auto-merge.** Rejected: the security-critical pins need a human decision,
  and CI does not re-measure the permission floor.

## Consequences

- Patch and minor updates arrive as a small number of reviewable pull requests.
- CI runs on each Dependabot pull request, so a broken update is visible before
  merge.
- A `rullama-permission`, `thiserror`, `rmcp`, or `atspi` pull request must not
  be merged without the re-measurement required by
  [D26](0026-security-critical-dependency-versions-are-measured-pins.md).
- Qt and other CMake dependencies remain a manual review item.
- Repository settings must keep Dependabot security updates enabled; the file
  alone does not enable them.
