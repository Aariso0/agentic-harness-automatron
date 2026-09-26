---
module: session-lifecycle
status: drafted
consumes: []
produces: [harness-runtime]
last-updated: 2026-09-26
---

# What it does
Manages the harness background process, provides the always-visible status UI element, and implements the global emergency kill-switch.

# In Use
- [adabraka-gpui](https://github.com/Augani/adabraka-gpui) - Provides the daemon-mode runtime, system tray integration, GPU-accelerated status UI, and global hotkey registration.
- [tokio](https://tokio.rs/) - Asynchronous runtime for handling concurrent API requests and background monitoring.

# Excluded
- [pynput](https://pypi.org/project/pynput/) / [rumps](https://github.com/rumpspy/rumps) - Python was rejected due to higher memory overhead and more complex distribution for a background daemon.
- [tray-hook](https://github.com/phtdacosta/tray-hook) - Node.js was rejected to avoid the overhead of a JS runtime for a low-level system bridge.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| Runtime | Rust | 1.80+ | Memory safety, low overhead, and excellent native OS bindings. |
| Framework | adabraka-gpui | 0.5.1 | All-in-one solution for daemon mode, tray icons, and global hotkeys. |
| Async Runtime | tokio | 1.36+ | Industry standard for high-performance async I/O in Rust. |
| UI Styling | GPUI Style | Built-in | Tailwind-like API for the status indicator UI. |

# File & Folder Layout
- `src/main.rs` - Entry point: initializes tokio and the gpui daemon.
- `src/lifecycle/mod.rs` - Session state management (start/stop/status).
- `src/lifecycle/tray.rs` - System tray icon and context menu implementation.
- `src/lifecycle/hotkeys.rs` - Global kill-switch shortcut registration.
- `src/lifecycle/status_ui.rs` - The always-visible on-screen status indicator.

# Setup Sequence
1. Install Rust toolchain via `rustup`.
2. Add `adabraka-gpui` and `tokio` (with `full` features) to `Cargo.toml`.
3. Configure OS-specific permissions for global hotkeys (e.g., Accessibility on macOS).
4. Initialize the GPUI daemon loop in `main.rs`.

# Why this shape
The choice of Rust and `adabraka-gpui` ensures the harness has a minimal memory footprint while providing a "single-binary" distribution. By using a framework specifically designed for daemon-mode applications, we avoid the instability of stitching together multiple disparate native libraries for the tray, hotkeys, and UI.

# Connections
- **Produces**: `harness-runtime` (The active background process that hosts all other modules and exposes the API to the Controller).

# Open Questions
- Should the "always-visible status UI" be a floating overlay or a taskbar-integrated element? (Assuming floating overlay for maximum visibility per spec).

# Build Notes for the Implementing Agent
- Ensure the global kill-switch is registered in a high-priority thread to guarantee termination even if the main event loop is blocked.
- The status UI must be set to "click-through" (ignored by mouse events) to avoid interfering with the agent's actual UI interactions.
