# Stack

This file is the single source of truth for the project's stack and versions.
Every version below is taken from a manifest, a lockfile, or a command run on
2026-12-09 or 2026-12-12. Anything that could not be verified is marked
**unverified**.

When a dependency is added, removed, or upgraded, update this file in the same
change. Other documents link here rather than restating versions.

---

## Languages and runtimes

| Component | Version | Source |
|---|---|---|
| Rust (root workspace) | edition 2021; MSRV `1.88` | `Cargo.toml` (`[package]`, `[workspace.package]`) |
| Rust (desktop UI) | edition 2021; MSRV `1.90` | `crates/desktop-ui/Cargo.toml` |
| Rust toolchain in use | `1.100.1` (`2026-11-25`) | `rustc --version`, `cargo --version` on 2026-12-09 |
| Node.js | `26.15.0` | `node --version` on 2026-12-12; test runner only, no npm dependencies |
| Python | `3.14.10` | `python3 --version` on 2026-12-09 |
| WebKitGTK | `4.1` ABI, `2.54.4` installed | `pkg-config --modversion webkit2gtk-4.1` on 2026-12-12 |
| GTK | `3.24.52` installed | `pkg-config --modversion gtk+-3.0` on 2026-12-12 |
| libayatana-appindicator | `0.6.1` installed | `pkg-config --modversion ayatana-appindicator3-0.1` on 2026-12-12 |

The root Rust MSRV, the desktop UI MSRV, and the installed toolchain are
different facts: each crate must build on its own minimum, and the local
toolchain is `1.100.1`. The desktop UI is its own workspace; see
[D39](../adr/0039-the-desktop-ui-is-its-own-cargo-workspace.md).

---

## Build tools and package managers

| Tool | Version | Source |
|---|---|---|
| Cargo | `1.100.1` | `cargo --version` on 2026-12-09 |
| Tauri CLI | `2.x` (`^2`), installed by the release workflow | `cargo install tauri-cli --version '^2'` |
| Python package install | requirements file | `Virtual_Input/requirements.txt` |

Node.js is present only as a test runner. There is no npm or pnpm lockfile, no
bundler, and no Node dependency for the shipped application.

---

## Continuous integration and dependency updates

| Tool | Configuration | Purpose |
|---|---|---|
| GitHub Actions | `.github/workflows/rust.yml`, `.github/workflows/desktop-ui.yml`, `.github/workflows/release.yml` | Root Rust CI and Desktop UI CI (both reusable), and the release.toml-driven release that runs them first |
| Dependabot | `.github/dependabot.yml` | Weekly Cargo, pip, and GitHub Actions version updates; the desktop UI is a second Cargo directory |
| Tauri bundler | `tauri-cli` `2.x` | deb, rpm, and AppImage bundling from `crates/desktop-ui` |
| `appimagetool` and `linuxdeploy` | Downloaded by the Tauri bundler at bundle time | AppImage assembly |
| System libraries | `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, GTK 3 | Build and runtime for the desktop UI |

The product name and version are in the root `release.toml`, not a stack entry.
The release contract is in [`release.md`](../operations/release.md) and
[D33](../adr/0033-release-metadata-lives-in-release-toml.md).

Dependabot policy is recorded in
[D30](../adr/0030-dependabot-manages-dependency-updates.md).

---

## Major Rust dependencies

The table lists direct dependencies and their resolved versions. Unless a row
says otherwise, the version comes from the root `Cargo.lock`. The Tauri rows,
`tauri-build`, `reqwest`, and `keyring` resolve from
`crates/desktop-ui/Cargo.lock`. The desktop UI lock
resolves `serde` 1.0.230 and `serde_json` 1.0.157. Third-party notices are in
[`../THIRD_PARTY_LICENSES/`](../../THIRD_PARTY_LICENSES/README.md).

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
| `tauri` | `=2.12.7` | `2.12.7` | Desktop UI shell, tray, and webview host |
| `tauri-build` | `2` | `2.7.6` | Desktop UI build script |
| `tauri-plugin-single-instance` | `2` | `2.5.5` | `--toggle` reaches the running instance |
| `tauri-plugin-global-shortcut` | `2.4` | `2.4.1` | X11-only `Alt+Space` summon |
| `image` | `0.25`, PNG only | `0.25.10` | Brand PNG decode for tray icons |
| `reqwest` | `0.13` | `0.13.5` | Provider HTTP calls from the desktop UI; rustls with aws-lc-rs |
| `keyring` | `4.2` | `4.2.0` | OS keyring storage for the provider key; Secret Service on Linux |
| `tray-icon` | via `tauri` | `0.25.1` | Linux tray backend |

`thiserror` also appears at `2.0.21` transitively through `rmcp`. The direct
dependency stays at `1.0.x`; the two majors coexist by design.

`rullama-permission` and `thiserror` are security-critical measured pins, not
routine dependency updates. See
[D26](../adr/0026-security-critical-dependency-versions-are-measured-pins.md).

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
[`../THIRD_PARTY_LICENSES/python-dependencies.md`](../../THIRD_PARTY_LICENSES/python-dependencies.md).

---

## Data stores and services

| Store | Location | Purpose |
|---|---|---|
| Audit log | `audit/audit.log` | Append-only JSONL permission decisions |
| Memory records | `memory/records.jsonl` | Long-term memory records |

There is no database server and no hosted service. Runtime state is local
files. The daemon communicates over a Unix domain socket on Unix
(`/tmp/automatron-harness.sock` by default) or a Windows named pipe
(`\\.\pipe\automatron-harness`). The desktop UI probes
`$XDG_RUNTIME_DIR/automatron/ui.sock` before the development default; the full
order is in [`desktop-ui.md`](../features/desktop-ui.md).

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

`crates/desktop-ui` (`automatron-ui`) is intentionally outside this workspace: it
is its own workspace with its own lockfile, because it needs the webview and tray
libraries that root CI does not install. See
[D39](../adr/0039-the-desktop-ui-is-its-own-cargo-workspace.md). The UI's
files and contracts are in [`desktop-ui.md`](../features/desktop-ui.md).
