# 0032: 0.1.0 ships unsigned Linux previews, including Flatpak

- Status: accepted
- Date: 2026-12-10

## Context

[D19](0019-linux-first-an-isolated-agent-desktop-plus-explicit-takeover-shipped-as-deb-rpm.md)
recorded signed apt/dnf repositories, systemd user units, and no Flatpak or
Snap for the finished product. Those decisions rest on capabilities the finished
agent desktop needs: a nested compositor, user units, `/dev/uinput`, and host
seat access.

The 0.1.0 tree does not have those subsystems. It has the Qt assistant, the
`fs-permission-gate` daemon, the fixture UI backend, the in-process MCP
gateway, and the standalone MCP bridge. The release needs to be installable and
runnable now, on Linux, without waiting for signing infrastructure or the agent
desktop.

## Decision

0.1.0 is an unsigned Linux preview with six artifacts:

- AppImage
- `tar.gz`
- `zip`
- deb
- rpm
- Flatpak bundle

The payload is the Qt `Voice-AI` assistant, `automatron-harness`,
`automatron-mcp`, the default permission policy, the desktop entry, the icon,
and the licence notices. Every artifact is built by
`.github/workflows/release.yml` from the version in `release.toml` (was `VERSION`
when this record was accepted; see [D33](0033-release-metadata-lives-in-release-toml.md)).

The package layout places the AppDir under `/opt/automatron` for deb/rpm and
exposes `/usr/bin/Voice-AI` as the launcher. AppImage and Flatpak run the same
staged AppDir. A small `Voice-AI` wrapper is installed both as `AppRun` at the
AppDir root and as `usr/bin/Voice-AI`. It creates
`$XDG_DATA_HOME/automatron`, copies the shipped policy into it on first run,
sets it as the working directory, and then executes `Voice-AI.bin`, resolving
either the sibling binary or `usr/bin/Voice-AI.bin`. That keeps the daemon's
relative `config/permissions.json`, `audit/audit.log`, and `memory/` paths out
of the user's home root. `linuxdeploy` runs with `NO_STRIP=1` so a mismatch
between its bundled `strip` and newer system library sections cannot fail the
build; the artifacts are larger as a result.

This record does not supersede D19's architecture or its eventual signed-repo
delivery. It defers the signed-repository and Flatpak-exclusion clauses for the
unsigned 0.1.0 preview only.

## Alternatives considered

- **Ship only AppImage.** Rejected by the release requirement: distro users
  need native packages, and the archive forms are the fallback for systems
  without FUSE.
- **Sign the packages now.** Rejected: the signing identity and repository
  hosting are not ready, and an unsigned preview is useful before they are.
- **Build the Flatpak from source inside `flatpak-builder`.** Deferred: the
  preview reuses the relocatable AppDir so the Flatpak carries the same Qt and
  Rust binaries as every other artifact. A source build is the right shape once
  the agent desktop lands.
- **Use the Flatpak sandbox for the full product.** Rejected for now: strict
  confinement cannot run the nested seat or `/dev/uinput` paths D19 describes.
  The 0.1.0 Flatpak runs the fixture-backed daemon and UI, not the agent
  desktop.

## Consequences

- Users can install the assistant, daemon, and MCP bridge on common Linux
  distributions without building from source.
- No artifact is signed and no package repository is published. Users must
  verify downloads out of band.
- The Flatpak is a preview of the UI and daemon, not the full agent desktop.
- The release workflow depends on `linuxdeploy` and its Qt plugin, `nFPM`, and
  `flatpak-builder` with the KDE 6.11 runtime.
- The AppImage needs FUSE at run time, or `--appimage-extract-and-run`.
