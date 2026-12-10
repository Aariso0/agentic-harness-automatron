# Release

The release version is the single line in [`../VERSION`](../VERSION). The
mechanics are recorded in
[D31](decisions/0031-version-file-drives-releases.md); the 0.1.0 artifact set
and its limits are in
[D32](decisions/0032-0-1-0-ships-unsigned-linux-previews-including-flatpak.md).

---

## Cutting a release

1. Change `VERSION`.
2. Merge to `main`.

`.github/workflows/release.yml` runs only when `VERSION` changed. It checks
that the `v<version>` tag does not exist, stamps the Cargo manifests with
`scripts/sync-version.sh`, builds the Rust binaries and the Qt UI, packages
them, and creates the GitHub release and tag.

`workflow_dispatch` repeats the process for the current `VERSION` when no tag
exists. It does not overwrite an existing release.

To reproduce locally:

```sh
sh scripts/sync-version.sh
cargo build --release -p fs-permission-gate --bin automatron-harness
cargo build --release -p automatron-mcp --bin automatron-mcp
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build --parallel
```

The packaging steps themselves run in the workflow, not in a local build.

---

## 0.1.0 artifacts

| Artifact | Contents |
|---|---|
| `Automatron-<version>-x86_64.AppImage` | Staged AppDir, Qt libraries bundled, `Voice-AI`, `automatron-harness`, `automatron-mcp` |
| `Automatron-<version>-linux-x86_64.tar.gz` | The same AppDir as a plain archive |
| `Automatron-<version>-linux-x86_64.zip` | The same AppDir as a zip |
| `automatron_<version>-1_amd64.deb` | AppDir under `/opt/automatron`, launcher at `/usr/bin/Voice-AI` |
| `automatron-<version>-1.x86_64.rpm` | The same payload as the deb |
| `Automatron-<version>.flatpak` | The same AppDir inside a Flatpak bundle |

All six are unsigned.

The archives and the AppImage run `AppRun`. The deb and rpm install
`/usr/bin/Voice-AI`, which runs `/opt/automatron/AppRun`. The Flatpak's command
is `automatron/AppRun`.

---

## What runs where

The UI searches for `automatron-harness` next to its own executable. Every
artifact puts both binaries in the same directory, so the bundled daemon is the
one the UI starts.

The `Voice-AI` wrapper is installed as `AppRun` at the AppDir root and as
`usr/bin/Voice-AI`. It creates `$XDG_DATA_HOME/automatron` (falling back to
`~/.local/share/automatron`), copies the shipped `config/permissions.json` into
it on first run, creates `audit/` and `memory/`, and runs the UI with that
directory as the working directory. The daemon therefore reads and writes
policy, audit, and memory state under that directory rather than scattering
`audit/audit.log` into whatever directory the launcher happened to use.
`linuxdeploy` is run with `NO_STRIP=1` to avoid strip failures on newer system
libraries; the trade-off is larger artifacts.

The daemon serves the UI on the platform default endpoint
(`/tmp/automatron-harness.sock` on Linux, the named pipe on Windows) and the
MCP gateway under `$XDG_RUNTIME_DIR/automatron/mcp.sock`. `automatron-mcp`
reads `AUTOMATRON_HARNESS_SOCKET` when a non-default endpoint is required.

---

## Limits

- The release is unsigned. No apt/dnf repository is published.
- The Flatpak runs the UI and the fixture-backed daemon. It does not provide
  the nested agent desktop, seat takeover, or `/dev/uinput` access described by
  [D19](decisions/0019-linux-first-an-isolated-agent-desktop-plus-explicit-takeover-shipped-as-deb-rpm.md).
- The AppImage needs FUSE at run time. On a host without FUSE, run it with
  `--appimage-extract-and-run`.
- The Flatpak runtime branch is `org.kde.Platform//6.11`. Changing it changes
  the base libraries every Flatpak user runs.
