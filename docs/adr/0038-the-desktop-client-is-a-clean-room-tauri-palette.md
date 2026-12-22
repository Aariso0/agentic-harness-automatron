# 0038: The desktop client is a clean-room Tauri palette

- Status: accepted
- Date: 2026-12-12

## Context

The desktop client was a Qt 6 / C++ application under `ui/`, built with CMake and
linked against Qt Core, Gui, Widgets, and Network. It owned the status orb,
consent cards, transcript, and kill control. Replacing it was a product decision,
not a migration: the new surface had to feel like a command palette, keep a tray
icon that always states the truth, and be maintainable in the same language as
the harness.

The replacement had to be clean-room. No class, stylesheet, image, string, or
window layout could be carried over from `ui/`.

## Decision

The desktop client is `automatron-ui`, a Rust + Tauri 2 application at
`crates/desktop-ui`. The window renders plain HTML, CSS, and ES modules in the
system webview. There is no Node build step, no bundler, and no npm dependency;
Node's built-in test runner executes renderer tests only. The Rust side owns the
socket client, daemon state, consent gating, tray, and process lifecycle.

Idle is red, working is blue, and stopped, offline, error, and unknown are grey.
The palette is the consent and emergency-stop surface, and the tray is the
guaranteed summon path with an X11-only best-effort `Alt+Space`.

## Alternatives considered

- **Keep Qt and restyle it.** Rejected: the task required a clean-room
  replacement, and keeping the C++ build would preserve the CMake/Qt toolchain
  the change is meant to remove.
- **egui or another immediate-mode Rust UI.** Rejected: it would need a second
  graphics stack and would not give the webview typography, blur, and compositing
  the visual target depends on.
- **Electron.** Rejected: it is a Node runtime and a second bundled browser, both
  forbidden by the runtime constraints.
- **A Tauri app with a JavaScript framework and bundler.** Rejected: the surface
  is small enough for plain modules, and a Node build step would add a second
  dependency ecosystem for no product gain.

## Consequences

- The product ships WebKitGTK and a tray host as runtime dependencies on Linux.
- The Qt, CMake, C++, and Flatpak surfaces are retired from the build, CI, and
  release paths.
- The clean-room rule is enforced by review; the old `ui/` tree is deleted only
  after the new crate passes its tests.
- The webview layer is tested through its pure renderer model under Node, not
  through a browser driver.
