# 0033: Release metadata lives in release.toml

- Status: accepted
- Date: 2026-12-10

## Context

[D31](0031-version-file-drives-releases.md) made a root `VERSION` file the
single release version. That file held only a version string. The release also
needs a product name for artifact filenames and the release title, and future
metadata such as package identity, licence, or homepage would otherwise spread
across the workflow, nFPM config, and Flatpak manifest.

The repository has no Node.js project, so a `package.json` would imply a
toolchain that is not present. CMake and shell also read the release metadata
directly; JSON is a poor fit for those readers.

## Decision

The repository root `release.toml` holds the release metadata:

```toml
[release]
name = "Automatron"
version = "0.1.0"
```

- `scripts/release-metadata.sh name|version` is the single shell reader.
- `scripts/sync-version.sh` reads the version through that script and stamps the
  root `Cargo.toml` package and `[workspace.package]` versions, plus any crate
  manifest that declares its own version.
- `cmake/ReleaseMetadata.cmake` is the CMake reader for the same fields.
  `CMakeLists.txt` and `ui/CMakeLists.txt` use it to set the project version and
  the `AUTOMATRON_VERSION` compile definition.
- `.github/workflows/release.yml` triggers when `release.toml` changes on
  `main`, reads both fields, and uses the name for artifact filenames and the
  release title, and the version for the tag, package metadata, and every
  artifact version.
- The version keeps the D31 rules: `x.y.z` with an optional pre-release or build
  suffix; CMake uses the leading `x.y.z`.

D31 is superseded. Its idempotent-tag, stamping, and single-edit release
mechanics otherwise stand. The accepted records keep their original wording;
this record is the current source.

## Alternatives considered

- **Keep `VERSION`.** Rejected: the product name stays duplicated in the
  workflow while the version lives in a separate file.
- **Use `package.json`.** Rejected: no Node project exists, and CMake and shell
  would have to parse JSON.
- **Use the `Cargo.toml` workspace version.** Rejected: CMake and the packaging
  workflow also build the Qt UI and read metadata outside Cargo. The Cargo
  manifest stays a consumer, not the source.
- **Move every package field into one manifest now.** Rejected for 0.1.0: the
  nFPM and Flatpak manifests still carry their own package identities. Only the
  fields with real readers move.

## Consequences

- Cutting a release means editing `[release] version` in `release.toml` and
  merging.
- Renaming the product changes artifact filenames and the release title without
  editing the workflow.
- Three small readers parse a deliberately limited TOML subset: a shell script,
  a CMake function, and the release test. Adding fields means teaching those
  readers.
- `tests/release_automation.rs` asserts that the metadata, the sync script, the
  CMake reader, and the workflow stay connected.
