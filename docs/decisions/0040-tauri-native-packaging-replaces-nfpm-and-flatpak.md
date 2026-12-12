# 0040: Tauri-native packaging replaces nfpm and Flatpak

- Status: accepted
- Date: 2026-12-12

## Context

The 0.1.0 preview was packaged by hand: a staged AppDir, linuxdeploy with the Qt
plugin, nfpm for deb and rpm, an AppImage, plain archives, and a Flatpak bundle.
Every one of those steps existed to carry the Qt runtime. The new UI is a Tauri
application, and the Tauri bundler already produces deb, rpm, and AppImage with
the correct desktop entry, icons, and dependencies.

Flatpak cannot run the nested seat, user units, or `/dev/uinput` this product is
designed for, and the Flatpak-specific workarounds (AppRun path, PNG icon export,
`eu-strip`) were maintenance for a format the product cannot fully support.

## Decision

Releases build the harness, the MCP server, and `automatron-ui`, then use the
Tauri bundler for deb, rpm, and AppImage. Plain `tar.gz` and `zip` archives are
staged from the same three binaries plus the permission baseline. No Qt, nfpm,
linuxdeploy Qt plugin, or Flatpak remains.

The Tauri bundle configuration maps the root release binaries into each Linux
package at `/usr/bin/automatron-harness` and `/usr/bin/automatron-mcp`, so the
installed UI finds its sibling harness exactly as the spawn contract requires.
The palette is `/usr/bin/automatron-ui`; the permission baseline is installed
under `/usr/share/automatron/config/`.

The deb and rpm declare WebKitGTK 4.1, GTK 3, and libayatana-appindicator as
runtime dependencies. The AppImage relies on the host's WebKitGTK.

## Alternatives considered

- **Keep nfpm and linuxdeploy.** Rejected: both existed to package the Qt
  runtime, and the Tauri bundler owns that work for its own runtime.
- **Keep Flatpak.** Rejected: the format cannot deliver the product's desktop
  and device contracts, and its build workarounds were specific to the Qt
  payload.
- **Ship only a tarball.** Rejected: deb and rpm are the supported install path
  and the release contract names them.
- **Write a new launcher wrapper to seed the data directory.** Rejected: the UI
  already seeds `audit/`, `memory/`, and `config/` on spawn, so a second launcher
  would duplicate the contract.

## Consequences

- The release workflow installs the webview and tray build dependencies instead
  of Qt and Flatpak.
- Bundling requires the root release binaries to exist before the Tauri bundle
  step; the workflow builds them first.
- The artifacts are unsigned, as before. The signed repository, user units, and
  udev rule remain open.
- The AppImage needs FUSE, or `--appimage-extract-and-run`, on the host.
