# Stack

This file is the single source of truth for the project's stack and versions.
Every version below is taken from a manifest, a lockfile, or a command run on
2026-12-09. Anything that could not be verified is marked **unverified**.

When a dependency is added, removed, or upgraded, update this file in the same
change. Other documents link here rather than restating versions.

---

## Languages and runtimes

| Component | Version | Source |
|---|---|---|
| Rust | edition 2021; MSRV `1.88` | `Cargo.toml` (`[package]`, `[workspace.package]`) |
| Rust toolchain in use | `1.100.1` (`2026-11-25`) | `rustc --version`, `cargo --version` on 2026-12-09 |
| C++ | `C++20` | `ui/CMakeLists.txt` (`CMAKE_CXX_STANDARD 20`) |
| Python | `3.14.10` | `python3 --version` on 2026-12-09 |
| CMake | minimum `3.21`; installed `4.5.1` | `ui/CMakeLists.txt`; `cmake --version` on 2026-12-09 |
| Qt | Qt 6, components `Core`, `Gui`, `Widgets`, `Network`; `Multimedia` optional | `ui/CMakeLists.txt` |

The Rust MSRV and the installed toolchain are different facts: the crate must
build on `1.88`, and the local toolchain is `1.100.1`.

---

## Build tools and package managers

| Tool | Version | Source |
|---|---|---|
| Cargo | `1.100.1` | `cargo --version` on 2026-12-09 |
| CMake | `4.5.1` installed; `3.21` minimum | `cmake --version`; `ui/CMakeLists.txt` |
| Python package install | requirements file | `Virtual_Input/requirements.txt` |

No Node.js package manager is present.

---

## Continuous integration and dependency updates

| Tool | Configuration | Purpose |
|---|---|---|
| GitHub Actions | `.github/workflows/rust.yml`, `.github/workflows/cmake-single-platform.yml`, `.github/workflows/release.yml` | Rust CI, Linux CMake CI (both reusable), and the release.toml-driven release that runs them first |
| Dependabot | `.github/dependabot.yml` | Weekly Cargo, pip, and GitHub Actions version updates |
| nFPM | `2.49.1` Linux release tarball, downloaded by the release workflow into `/usr/local/bin` | deb and rpm packaging |
| linuxdeploy | continuous `linuxdeploy`, `linuxdeploy-plugin-qt`, `linuxdeploy-plugin-appimage`, and `appimagetool` AppImages; downloaded by the release workflow | AppImage and bundled Qt runtime |
| flatpak-builder | Ubuntu package; runtime `org.kde.Platform//6.11` | Flatpak bundle |

The product name and version are in the root `release.toml`, not a stack entry.
The release contract is in [`release.md`](release.md) and
[D33](decisions/0033-release-metadata-lives-in-release-toml.md).

Dependabot policy is recorded in
[D30](decisions/0030-dependabot-manages-dependency-updates.md).

---

## Major Rust dependencies

The table lists direct workspace dependencies and the versions resolved in
`Cargo.lock`. The full transitive tree is in `Cargo.lock`; third-party notices
are in [`../THIRD_PARTY_LICENSES/`](../THIRD_PARTY_LICENSES/README.md).

| Dependency | Manifest requirement | Resolved | Role |
|---|---|---|---|
| `serde` | `1.0` | `1.0.229` | Serialization |
| `serde_json` | `1.0` | `1.0.151` | JSON wire format |
| `thiserror` | `1.0` | `1.0.69` | Typed errors; held at 1.0.x |
| `tokio` | `1.36` | `1.53.1` | Async runtime |
| `tokio-util` | `0.7` | `0.7.19` | Async I/O utilities |
| `tracing` | `0.1` | `0.1.44` | Structured logging |
| `tracing-subscriber` | `0.3` | `0.3.23` | Log subscriber; pinned to `stderr` |
| `async-trait` | `0.1` | `0.1.92` | Async trait methods |
| `chrono` | `0.4` | `0.4.45` | Timestamps |
| `uuid` | `1.0` | `1.26.1` | Request/session identifiers |
| `rmcp` | `=3.6.0` | `3.6.0` | Model-facing MCP server and client |
| `rullama-permission` | `0.12.0` | `0.12.0` | Permission policy engine; measured pin |
| `atspi` | `=0.30.0` | `0.30.0` | Linux AT-SPI2 backend prototype |

`thiserror` also appears at `2.0.21` transitively through `rmcp`. The direct
dependency stays at `1.0.x`; the two majors coexist by design.

`rullama-permission` and `thiserror` are security-critical measured pins, not
routine dependency updates. See
[D26](decisions/0026-security-critical-dependency-versions-are-measured-pins.md).

---

## Python dependencies

`Virtual_Input/requirements.txt` declares version ranges, not exact pins:

| Package | Requirement |
|---|---|
| `ollama` | `>=0.6.3` |
| `pydantic` | `>=2.9.0` |
| `pydantic-core` | `==2.50.1` |
| `httpx` | `>=0.27.0` |
| `httpcore` | `>=1.0.9` |
| `anyio` | `>=4.15.1` |
| `certifi` | `>=2026.7.22` |
| `idna` | `>=3.20` |
| `h11` | `>=0.16.0` |
| `annotated-types` | `>=0.6.0` |
| `typing-extensions` | `>=4.16.0` |
| `typing-inspection` | `>=0.4.4` |

Python dependency notices are in
[`../THIRD_PARTY_LICENSES/python-dependencies.md`](../THIRD_PARTY_LICENSES/python-dependencies.md).

---

## Data stores and services

| Store | Location | Purpose |
|---|---|---|
| Audit log | `audit/audit.log` | Append-only JSONL permission decisions |
| Memory records | `memory/records.jsonl` | Long-term memory records |

There is no database server and no hosted service. Runtime state is local
files. The daemon communicates over a Unix domain socket on Unix
(`/tmp/automatron-harness.sock` by default) or a Windows named pipe
(`\\.\pipe\automatron-harness`).

---

## Workspace crates

The workspace root is the `fs-permission-gate` package with
`members = ["crates/*"]`. Workspace crates inherit `version`, `edition`,
`rust-version`, `license`, and `[lints]` from `[workspace.package]`.

| Crate | Role |
|---|---|
| `ui-introspection` | Read-only facade and pipeline orchestration |
| `ui-introspection-role` | Shared role vocabulary |
| `ui-introspection-error` | Shared typed errors (leaf) |
| `backend-trait` | Object-safe UI backend seam |
| `backend-fixture` | Deterministic synthetic backend for tests |
| `backend-linux` | Linux AT-SPI2 backend prototype |
| `tree-walker` | Bounded, cycle-safe traversal |
| `node-arena` | Flat tree storage |
| `normalizer` | OS role normalisation |
| `tree-pruner` | Noise-reduction predicates |
| `query-engine` | Selector parser and matcher |
| `harness-ipc` | Shared request/response wire types |
| `mcp` (`automatron-mcp`) | Model-facing MCP server |
| `mcp-host` | Aggregated MCP gateway |

The UI is a separate CMake/Qt6 target under `ui/`.
