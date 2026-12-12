---
module: session-lifecycle
status: drafted
consumes: [service-unit]
produces: [harness-runtime, session-state]
last-updated: 2026-11-03
---

# What it does
Owns the life of the harness process: single-instance enforcement, socket
creation, graceful start and stop, the global kill switch, and the
`session_state` stream the UI renders. It supervises child processes — the
agent, desktop sessions, sandboxed servers — and guarantees that a kill reaches
all of them.

# In Use
- [tokio](https://tokio.rs/) — runtime, signal handling, per-client tasks,
  shutdown coordination.
- [tokio-util](https://docs.rs/tokio-util/) — one root `CancellationToken`;
  every long-lived task holds a child token, so a kill is one cancel plus a
  deadline, not a broadcast that may be missed.
- [nix](https://crates.io/crates/nix) — `killpg` for the process group, `waitpid`
  for reaping, and signal handling on Unix. 0.31.3, MIT.
- [serde](https://serde.rs/) / [serde_json](https://docs.rs/serde_json/) — the
  `session_state` messages and the existing IPC envelope.

### License audit
Checked 2026-11-03. Every item is already a workspace dependency; no new licence
surface and no GUI toolkit.

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| tokio 1.54.1 | `MIT` | Allowed | MIT only. | None |
| tokio-util 0.7.20 | `MIT` | Allowed | MIT only. | None |
| nix 0.31.3 | `MIT` | Allowed | MIT only. | None |
| serde / serde_json 1.0 | `MIT OR Apache-2.0` | Allowed | Elect MIT. | None |

`adabraka-gpui` is **withdrawn** from this module. It was chosen for a tray and a
floating status overlay, but the product's UI is the Tauri palette and the
tray/orb belongs to it. Shipping a second GUI toolkit inside a headless daemon
would add 700+ transitive crates and an Apache-2.0 NOTICE duty for a surface the
UI already draws.

# Excluded
- **A tray icon, floating overlay, or status window.** The desktop UI renders all
  three from `session_state`. A daemon that draws is a daemon that needs a
  display, and the harness must start before the UI.
- **Global hotkey registration.** `Alt+Space` is captured by the desktop UI,
  which is a desktop application with a real window and an input context.
- **Spawning the desktop UI.** The palette spawns the harness when no endpoint is
  live; the harness never launches a GUI.
- **Self-restart.** systemd restarts a failed unit; a daemon that restarts itself
  hides the crash.
- **Per-session state in the daemon's memory only.** The state is broadcast and
  derivable from the registry; a UI reconnect must not need a daemon restart.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| Runtime | Rust | 1.88+ | Workspace baseline. |
| Async | `tokio` | 1.54.1 | One reactor for IPC, gateway, and supervision. |
| Cancellation | `tokio-util` | 0.7.20 | Root token + per-task children; kill is structured, not best-effort. |
| Signals / process groups | `nix` | `=0.31.3` | `SIGTERM` → grace → `SIGKILL` on the process group. |
| IPC | Unix socket, newline JSON | — | `$XDG_RUNTIME_DIR/automatron/ui.sock`; the dev fallback is `/tmp/automatron-harness.sock`. |
| Service | systemd user unit | distro version | `RuntimeDirectory=automatron`, `Restart=on-failure`. |

# File & Folder Layout
```
src/
  main.rs              ← bootstrap: args, doctor, runtime, run_until_shutdown
  lifecycle/mod.rs     ← Lifecycle: state machine, start/stop/status
  lifecycle/singleton.rs ← pidfile + socket ownership guard
  lifecycle/shutdown.rs  ← root token, ordered teardown, deadline
  lifecycle/kill.rs      ← kill switch: IPC `kill`, SIGINT/SIGTERM, escalation
  lifecycle/state.rs     ← session_state broadcast to every client
  ipc/mod.rs           ← multi-client listener (existing)
  ipc/protocol.rs      ← envelope + `kill` / `session_state` messages
```

# Setup Sequence
1. Parse args and refuse a second instance: if the socket exists and answers
   `ping`, exit with `AlreadyRunning`; if it is stale and owned by the same uid,
   remove it; otherwise refuse.
2. Create `$XDG_RUNTIME_DIR/automatron` (mode `0700`), bind `ui.sock` (mode
   `0600`), and write the pidfile.
3. Start the subsystems in order: audit writer → permission gate → backend →
   IPC listener → MCP gateway. A failure at any step unwinds the previous ones.
4. Serve until a root cancel: `kill` message, `SIGINT`, `SIGTERM`, or a fatal
   listener error.
5. Shut down in order: stop accepting → cancel the agent (≤500 ms) → stop
   desktop sessions (≤1 s) → kill sandboxed children (process group) → close the
   gateway and sockets → remove the pidfile and socket.
6. Broadcast `session_state` on every transition; a client that connects mid-life
   receives the current state first.

# Why this shape
- **The UI owns pixels; the daemon owns processes.** Moving the tray and hotkeys
  to the desktop UI removes a GUI dependency from a headless service and makes
  the daemon startable from systemd before any session UI exists.
- **One root token.** A kill that races a new task is the classic failure; a
  token hierarchy makes "no new work after kill" structural.
- **Ordered teardown with deadlines.** Killing the compositor before the apps
  leaves orphans; waiting forever on a wedged child leaves a zombie. Each step
  has a deadline and the overrun is reported.
- **The kill switch is not a permission.** Any connected client may send `kill`;
  it never needs consent. It is the one action that must always work.

# Connections
- **Consumes:** `service-unit` (the systemd unit that starts and restarts it).
- **Produces:** `harness-runtime` (the live process every other module runs in)
  and `session-state` (idle, starting, running, acting, needs-consent, stopping,
  terminated, failed) for the desktop UI and the agent.

# Open Questions
None. The overlay-or-taskbar question is settled: the UI decides how to render
the state; this module only emits it.

# Implementation Notes
- **Kill is idempotent.** A second `kill` during teardown returns `Stopping`, not
  an error.
- **No `SIGKILL` of self.** The daemon cancels and exits; systemd escalates only
  if it fails to stop within `TimeoutStopSec`.
- **The pidfile is advisory.** The socket handshake is the real single-instance
  check; a stale pidfile must not block a restart.
- **State is a value, not an event.** A new client gets the current
  `session_state` on connect; it does not have to wait for the next transition.
