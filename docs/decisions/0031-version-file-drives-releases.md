# 0031: One `VERSION` file drives every release surface

- Status: superseded by 0033
- Date: 2026-12-10

## Context

The version was written in three places that had already drifted from the UI's
`1.0.0`: the root `Cargo.toml`, the workspace `[workspace.package]`, and
`ui/CMakeLists.txt`. Release artifacts, package names, tags, and the app's own
reported version all need the same value, and none of them read from a shared
source.

The 0.1.0 release is cut by changing one value and letting automation rebuild
and republish everything. A second file to edit defeats that.

## Decision

The repository root `VERSION` file is the single release version. It contains
one line, for example `0.1.0`.

- `scripts/sync-version.sh` reads `VERSION` and stamps the root `Cargo.toml`
  package and `[workspace.package]` versions, plus any crate manifest that
  declares its own version.
- `CMakeLists.txt` and `ui/CMakeLists.txt` read `VERSION` at configure time and
  pass it to `project(... VERSION ...)`.
- The UI compiles the value in as `AUTOMATRON_VERSION` and reports it through
  `QApplication::applicationVersion`.
- `.github/workflows/release.yml` triggers when `VERSION` changes on `main`,
  stamps the Cargo manifests in the runner, and uses the same value for the Git
  tag, every artifact name, the deb/rpm metadata, and the Flatpak bundle.
- The release is skipped when the matching `v<version>` tag already exists, so
  re-running the workflow is idempotent.
- `tests/release_automation.rs` proves the script stamps both workspace
  versions and a crate version, and that the release workflow stays wired to
  `VERSION`.

`Cargo.lock` is updated by the release build after stamping; the stamped
manifests are build inputs, not committed changes.

## Alternatives considered

- **Bump the manifests by hand in the release pull request.** Rejected: it is
  the drift this decision removes.
- **Keep `VERSION` but require a CI check that the manifests already match.**
  Rejected: it makes a version bump a multi-file edit again.
- **Use a Cargo workspace environment variable.** Cargo has no supported way to
  read `version` from a file, so the manifest still needs a literal.
- **Tag-only releases with no `VERSION` file.** Rejected: the tag is created by
  automation, so the human-facing input still has to be a tracked file.

## Consequences

- Changing `VERSION` and merging is the whole release action.
- A local build without running `scripts/sync-version.sh` still reports the
  committed Cargo version. The release runner always stamps first, so published
  artifacts and tags agree with `VERSION`.
- The release workflow needs no write access to the repository contents beyond
  creating the tag and release.
- A version that is not `x.y.z` (with optional pre-release or build suffix) is
  rejected by the test before it can reach a package manager.
