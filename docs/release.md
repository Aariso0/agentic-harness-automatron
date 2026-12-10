# Release

Release metadata is in [`../release.toml`](../release.toml):

```toml
[release]
name = "Automatron"
version = "0.1.0"
```

The mechanics are recorded in
[D33](decisions/0033-release-metadata-lives-in-release-toml.md), which
supersedes [D31](decisions/0031-version-file-drives-releases.md). The 0.1.0
artifact set and its limits are in
[D32](decisions/0032-0-1-0-ships-unsigned-linux-previews-including-flatpak.md).

---

## Cutting a release

1. Change `[release] version` in `release.toml`.
2. Merge to `main`.

`.github/workflows/release.yml` runs only when `release.toml` changed. It first
calls the Rust CI and CMake CI workflows as reusable workflows and starts the
release job only when both pass (see
[D34](decisions/0034-releases-run-the-ci-workflows-first.md)). It then checks
that the `v<version>` tag does not exist, reads the name and version with
`scripts/release-metadata.sh`, stamps the Cargo manifests with
`scripts/sync-version.sh`, builds the Rust binaries and the Qt UI, packages
them, and creates the GitHub release and tag. The name supplies artifact
filenames and the release title.

`workflow_dispatch` repeats the process for the current `release.toml` version
when no tag exists. It does not overwrite an existing release.

To reproduce locally:

```sh
sh scripts/release-metadata.sh version
sh scripts/release-metadata.sh name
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

The `Automatron-` prefix and the release title come from `[release] name`.
Debian and RPM package names stay `automatron` to follow their lowercase naming
rules. All six artifacts are unsigned.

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
libraries; the trade-off is larger artifacts. `flatpak-builder` does strip the
staged binaries into separate debug info and needs `eu-strip` on the runner, so
the release workflow installs `elfutils`. The Flatpak `command` is
`/app/automatron/AppRun`: a relative command is looked up under `/app/bin`,
while the manifest copies the AppDir to `/app/automatron` (see
[D35](decisions/0035-the-flatpak-runs-the-copied-appdir-apprun.md)). The Flatpak
installs the 256x256 PNG that the AppDir renders, not the SVG:
`flatpak build-export` validates every icon with the host's gdk-pixbuf, and the
runner has no SVG loader (see
[D36](decisions/0036-the-flatpak-exports-the-rendered-png-icon.md)).

The daemon serves the UI on the platform default endpoint
(`/tmp/automatron-harness.sock` on Linux, the named pipe on Windows) and the
MCP gateway under `$XDG_RUNTIME_DIR/automatron/mcp.sock`. `automatron-mcp`
reads `AUTOMATRON_HARNESS_SOCKET` when a non-default endpoint is required.

---

## Limits

- The release is unsigned. No apt/dnf repository is published.
- The release commit runs the full Rust and CMake CI again before anything is
  built; a red test suite stops the release.
- The Flatpak runs the UI and the fixture-backed daemon. It does not provide
  the nested agent desktop, seat takeover, or `/dev/uinput` access described by
  [D19](decisions/0019-linux-first-an-isolated-agent-desktop-plus-explicit-takeover-shipped-as-deb-rpm.md).
- The AppImage needs FUSE at run time. On a host without FUSE, run it with
  `--appimage-extract-and-run`.
- The Flatpak runtime branch is `org.kde.Platform//6.11`. Changing it changes
  the base libraries every Flatpak user runs.
