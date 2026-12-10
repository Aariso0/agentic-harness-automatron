# 0034: Releases run the CI workflows before publishing

- Status: accepted
- Date: 2026-12-10

## Context

`.github/workflows/release.yml` publishes six artifacts and a GitHub release when
`release.toml` changes on `main`, and on `workflow_dispatch`. The Rust CI and
CMake CI workflows run on the same push, but no dependency connected them to the
release. A failing test or a broken CMake build could therefore still produce a
tagged, published release.

## Decision

The release job runs the existing CI workflows before it does any release work.

- `rust.yml` and `cmake-single-platform.yml` add `workflow_call` to their `on`
  triggers. They stay directly triggered by `push`, `pull_request`, and
  `workflow_dispatch`, so standalone CI is unchanged.
- `release.yml` declares a `rust-ci` job that calls `rust.yml` and a `cmake-ci`
  job that calls `cmake-single-platform.yml`.
- The `release` job declares `needs: [rust-ci, cmake-ci]`. A failed or cancelled
  CI job leaves the release job skipped, so nothing is built or published.
- The two called workflows include both the caller's name and their own name in
  the concurrency group: `${{ github.workflow }}-rust-${{ github.ref }}` and
  `${{ github.workflow }}-cmake-${{ github.ref }}`. A called workflow sees the
  caller's name in `${{ github.workflow }}`, so one shared group would make the
  two calls cancel each other, and dropping the caller name would let the
  standalone CI run cancel the release's copy on the same push.

## Alternatives considered

- **Repeat the test commands inside the release job.** Rejected: the release
  copy would drift from the CI workflows it is supposed to enforce.
- **Trigger the release with `workflow_run` after CI completes.** Rejected: two
  CI workflows complete independently, so the release would need to coordinate
  two events and filter by branch and conclusion, and the release would no
  longer appear as one run.
- **Require CI status checks through branch protection.** Rejected: it does not
  gate `workflow_dispatch`, and it does not prove the tagged commit is the one
  that passed.
- **Chain only the Rust tests and skip the CMake CI.** Rejected: the release
  ships a Qt UI, so a broken CMake build must block it.

## Consequences

- A release runs the full Rust test suite and both CMake build types again on the
  release commit. That costs runner minutes and delays the release.
- A failing test stops the release before the first artifact is built; the
  `release` job is skipped rather than failed.
- Renaming or removing a called workflow file breaks the release wiring.
  `tests/release_automation.rs` fails on that change.
- `workflow_dispatch` is gated the same way as a `release.toml` push.
