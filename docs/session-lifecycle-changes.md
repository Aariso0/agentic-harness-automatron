# Session Lifecycle Changes

This document summarizes the session lifecycle work in [PR #31](https://github.com/Aariso0/agentic-harness-automatron/pull/31).

## What changed

- The daemon owns shared session state. Stopping a session no longer shuts down the daemon; resuming reactivates the session while the daemon is available.
- Stopping cancels current prompt work. Daemon shutdown remains a separate operation.
- The desktop UI identifies itself when connecting, so the daemon can report whether a UI is attached.
- A read-only `get_session_status` request reports whether the session is active, UI attachment, and configured scope. MCP can read this status but does not start, stop, or supervise the daemon.
- The Qt controls now send stop and resume actions through IPC. No platform-specific hotkey implementation was added.
- Lifecycle documentation and module tracking were corrected. The module remains drafted because real global hotkey registration is still unimplemented.

## Verification

- `cargo test` passed all 74 tests, including lifecycle IPC and MCP status coverage.
- `git diff --check` passed.
- The Qt UI build was not run because CMake was unavailable in the environment.

## Main files

- `src/lifecycle/mod.rs` — lifecycle state, stop/resume, daemon shutdown, and UI attachment tracking.
- `src/ipc/` — client role handshake, status requests, and session control behavior.
- `crates/harness-ipc/` and `crates/mcp/` — read-only lifecycle status API and MCP tool.
- `tests/session_lifecycle.rs` and `tests/mcp_e2e.rs` — lifecycle and status integration coverage.
- `modules/session-lifecycle.md` and `docs/protocol.md` — module and wire protocol documentation.
