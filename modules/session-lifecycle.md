---
module: session-lifecycle
status: drafted
consumes: [harness-runtime, desktop-ui-connection]
produces: [session-status, session-control]
last-updated: 2026-12-18
---

# What it does

Owns the daemon's session state and process shutdown signal. A session can be
stopped and resumed while the daemon stays available. Process shutdown is a
separate operation.

# Ownership

- The Qt application owns the orb, popup, and operator controls. It identifies
  itself when it connects so the daemon can report whether a desktop UI is
  attached.
- The Rust daemon owns the shared session state, configured path scope, UI
  attachment count, and process shutdown signal.
- The MCP server is a client. It can read session status, but it does not start,
  stop, or supervise the daemon.
- The daemon starts with the application/runtime. Run it with
  `cargo run --bin automatron-harness` when it is not already running.

# Session contract

| Operation | Effect |
|---|---|
| Start | Daemon startup creates an active session with the configured scope. |
| Stop | Marks the session stopped and cancels current work; the daemon keeps serving IPC. |
| Resume | Re-enables the session if the daemon has not begun process shutdown. |
| Shutdown | Ends the daemon listener. SIGINT and application process exit use this path. |
| Status | Reports session activity, desktop UI attachment, and configured scope. |

`UiMessage::Kill` and `UiMessage::Resume` are desktop controls. `UiRequest::GetSessionStatus`
is read-only and is available to the Qt UI and MCP client. A `client_hello` message
marks a desktop UI connection; ordinary request clients do not count as UI attachments.

# In Use

- `tokio` - IPC listener, task coordination, and shutdown notification.
- Qt application - orb, popup, and control surface.
- `src/lifecycle/mod.rs` - shared lifecycle state and attachment guard.
- `src/ipc/` - session control, status requests, and connection roles.

# Not in scope

- MCP does not launch or supervise the daemon.
- This module does not implement a platform-specific global hotkey backend.
  The existing Qt hotkey signal is routed to session stop; real registration
  remains an implementation gap, so this card stays drafted.
- UI presentation and accessibility backends belong to their respective modules.

# Verification

- Unit tests cover stop/resume, daemon shutdown, scope, and UI attachment counts.
- `tests/session_lifecycle.rs` covers the IPC stop/resume/status path and verifies
  that stopping a session leaves the daemon alive.
- `tests/mcp_e2e.rs` verifies the read-only MCP status tool and that an MCP
  request connection is not counted as a desktop UI attachment.
