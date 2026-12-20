# 0039: The desktop UI is its own Cargo workspace

- Status: accepted
- Date: 2026-12-12

## Context

The root Cargo workspace builds the daemon, the perception crates, and the MCP
servers. It is deliberately GUI-free so CI can test it on a runner without
WebKitGTK, GTK, or a tray host. The Tauri application needs those system
libraries, a newer Rust minimum than the root workspace, an exact Tauri pin, and
its own dependency graph.

Putting the UI in the same workspace would make every root `cargo test` resolve
Tauri and the system libraries, and would force the root lockfile to carry the
webview stack. Keeping a separate workspace also keeps the root MSRV contract
independent from the plugin that requires a newer toolchain.

## Decision

`crates/desktop-ui` declares `[workspace]` in its own manifest and the root
workspace lists it in `exclude`. The crate owns `crates/desktop-ui/Cargo.lock`
and pins Tauri to an exact version. Root CI stays GUI-free; a separate Desktop UI
workflow installs the system libraries, builds the crate, and runs its Rust and
Node tests.

Version stamping still walks `crates/*/Cargo.toml`, so the release script covers
the UI manifest. The UI build updates its own lockfile after stamping.

## Alternatives considered

- **Add the UI to the root workspace.** Rejected: it would put a webview
  toolchain and a platform tray library in every root build and test job.
- **Put the UI in a separate repository.** Rejected: the UI is part of this
  product, its wire contract lives here, and the release builds it with the
  daemon.
- **Use a virtual workspace at the root with feature-gated members.** Rejected:
  Cargo workspace membership is not per-job conditional; the resolve still
  includes the UI.

## Consequences

- There are two lockfiles and two test commands.
- A release must build the root binaries first, then the UI, so the bundle can
  place both binaries side by side.
- The root workspace's MSRV stays at its current value while the UI declares its
  own.
- The separate workflow is the only job that installs WebKitGTK and the tray
  host.
