# 0035: The Flatpak runs the AppRun from the copied AppDir

- Status: accepted
- Date: 2026-12-10

## Context

[D32](0032-0-1-0-ships-unsigned-linux-previews-including-flatpak.md) says the
Flatpak reuses the staged AppDir. The manifest copies that AppDir to
`/app/automatron`.

The first 0.1.0 release run failed with `Command 'automatron/AppRun' not found`.
`flatpak-builder` resolves a relative `command` under `/app/bin`, not under
`/app`, so the relative form never matched the copied tree. The same run also
failed earlier because `flatpak-builder` strips staged binaries with `eu-strip`,
which the release runner did not install.

## Decision

The Flatpak manifest sets `command: /app/automatron/AppRun`. An absolute command
that starts with `/app/` is resolved by `flatpak-builder` against the build's
`files/` directory, so validation and launch point at the same file inside the
bundle.

The release workflow installs `elfutils`, which supplies `eu-strip`, so the
default stripping can run.

## Alternatives considered

- **Put a launcher at `/app/bin/Voice-AI`.** This would allow the relative
  `Voice-AI` command, but adds a second launcher location that exists only in
  the Flatpak.
- **Disable stripping in `flatpak-builder`.** The stripped binaries are split
  into separate debug info, which keeps the bundle smaller. Installing the tool
  the builder expects was simpler than changing that behavior.
- **Copy the AppDir to `/app/bin`.** Rejected: the wrapper already resolves its
  own directory, and `/app/automatron` keeps the payload out of the executable
  directory.

## Consequences

- The Flatpak launches `/app/automatron/AppRun`; the AppDir root `AppRun` and
  the wrapper's relative lookups stay unchanged.
- The release runner depends on `elfutils`. `tests/release_automation.rs`
  asserts both the command and the package.
- If the manifest ever copies the AppDir somewhere other than `/app/automatron`,
  the command and the test must change together.
