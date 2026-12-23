# Release

Release metadata is in [`../release.toml`](../../release.toml):

```toml
[release]
name = "Automatron"
version = "0.1.0"
```

The mechanics are recorded in
[D33](../adr/0033-release-metadata-lives-in-release-toml.md), which
supersedes [D31](../adr/0031-version-file-drives-releases.md). The move to
Tauri-native packaging is decision record 0040.

---

## Cutting a release

1. Change `[release] version` in `release.toml`.
2. Merge to `main`.

`.github/workflows/release.yml` runs only when `release.toml` changed. It first
calls the Rust CI and Desktop UI CI workflows as reusable workflows and starts
the release job only when both pass (see
[D34](../adr/0034-releases-run-the-ci-workflows-first.md)). It then checks
that the `v<version>` tag does not exist, reads the name and version with
`scripts/release-metadata.sh`, stamps the Cargo manifests with
`scripts/sync-version.sh`, and creates the GitHub release and tag.

The release build uses the same system packages as desktop UI CI, including
`cmake` for the TLS stack the UI now links (`reqwest` / `aws-lc-sys`). The list
in [`.github/workflows/desktop-ui.yml`](../../.github/workflows/desktop-ui.yml) is
the reference.

`workflow_dispatch` repeats the process for the current `release.toml` version
when no tag exists. It does not overwrite an existing release.

To reproduce locally:

```sh
sh scripts/release-metadata.sh version
sh scripts/sync-version.sh
cargo build --release -p fs-permission-gate --bin automatron-harness
cargo build --release -p automatron-mcp --bin automatron-mcp
cargo install tauri-cli --version '^2' --locked
cd crates/desktop-ui
cargo tauri build --bundles deb,rpm,appimage
```

The root release binaries must exist before the Tauri bundle step, because the
bundle configuration copies them into the Linux packages.

---

## Artifacts

| Artifact | Contents |
|---|---|
| `Automatron_<version>_amd64.AppImage` | Tauri AppImage with `automatron-ui`, `automatron-harness`, `automatron-mcp`, permission baseline, license |
| `Automatron-<version>-linux-x86_64.tar.gz` | The three binaries under `bin/`, the permission baseline under `config/`, licenses |
| `Automatron-<version>-linux-x86_64.zip` | The same staged tree |
| `automatron_<version>_amd64.deb` | `/usr/bin/automatron-ui`, `/usr/bin/automatron-harness`, `/usr/bin/automatron-mcp`, `/usr/share/automatron/config/permissions.json` |
| `automatron-<version>-1.x86_64.rpm` | The same payload as the deb; the Tauri RPM release is `1` |

The archive `Automatron-` prefix and the release title come from `[release]
name`. Tauri kebab-cases the package name, so deb and rpm stay `automatron`. All
five artifacts are unsigned.

The bundles place all three binaries in `/usr/bin` so the UI finds its sibling
harness. The archives use the same layout under a staging directory. The palette
seeds `$XDG_DATA_HOME/automatron` (falling back to
`~/.local/share/automatron`) on first spawn, so no launcher wrapper is needed.

---

## What runs where

The UI searches for `automatron-harness` next to its own executable. Every
artifact puts both binaries in the same directory, so the bundled daemon is the
one the UI starts if no live endpoint exists.

The daemon serves the UI on the platform default endpoint
(`/tmp/automatron-harness.sock` on Linux, the named pipe on Windows) and the MCP
gateway under `$XDG_RUNTIME_DIR/automatron/mcp.sock`. The UI probes
`$XDG_RUNTIME_DIR/automatron/ui.sock` first. `automatron-mcp` reads
`AUTOMATRON_HARNESS_SOCKET` when a non-default endpoint is required. The full
endpoint and spawn contract is in [`desktop-ui.md`](../features/desktop-ui.md).

The deb and rpm declare the WebKitGTK ABI, GTK, and libayatana-appindicator as
runtime dependencies; the versions are in [`technology-stack.md`](../architecture/technology-stack.md). The AppImage
relies on the host's WebKitGTK and tray host.
The palette is X11-friendly; on Wayland the tray and `--toggle` are the guaranteed
summon paths, because the global shortcut is X11-only.

---

## Limits

- The release is unsigned. No apt/dnf repository is published.
- The release commit runs the full Rust and Desktop UI CI again before anything
  is built; a red test suite stops the release.
- The `0.1.0` preview published on 2026-12-10 used the retired desktop
  pipeline. The next release uses the Tauri pipeline described here.
- The signed repository, systemd user units, and the udev rule remain open. See
  [`status.md`](../status.md).
- The AppImage needs FUSE at run time. On a host without FUSE, run it with
  `--appimage-extract-and-run`.
- Only Linux x86_64 is built. Windows and macOS packaging are out of scope.
