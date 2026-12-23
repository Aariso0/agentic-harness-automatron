---
module: mcp-host
status: partial
consumes: [ui-state-snapshot, input-action-result, permission-decision]
produces: [mcp-tool-result, mcp-tool-catalog, tool-event]
last-updated: 2026-11-04
---

# What it does
Hosts every MCP server the product ships and exposes them as **one aggregated
MCP endpoint** on a Unix socket. It owns the registry, the tool namespace, the
lifecycle of sandboxed child servers, and the permission hook in front of every
dispatch. It does not reason: the catalog is built from what servers declare,
and every call is routed, gated, and audited — never planned.

# In Use
- [rmcp](https://crates.io/crates/rmcp) — MCP server/client SDK. The gateway is an
  `rmcp` server; in-process first-party servers are `rmcp` servers mounted over a
  duplex; child servers are `rmcp` clients over stdio.
- [tokio](https://tokio.rs/) — gateway accept loop, per-call tasks, deadlines.
- [tokio-util](https://docs.rs/tokio-util/) — `CancellationToken` per call and
  `LengthDelimitedCodec` where framing is not newline JSON.
- [harness-ipc](https://docs.rs/serde/) — the daemon's shared wire types; the
  gateway reuses `WireError` and the consent types rather than inventing a
  second error vocabulary.
- [tracing](https://docs.rs/tracing/) — structured logs to `stderr` and the
  `tool_event` stream. Never to `stdout`.

### License audit
Checked 2026-11-03 against the crates.io registry API. Project model: **closed
source, commercial** (see `_shared/project-constraints.md` § Licensing).

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| rmcp 3.6.0 | `Apache-2.0` | Semi-usable | Apache only; no MIT election. Include the license text and any upstream NOTICE. | Record in `_shared/NOTICE.md` |
| tokio 1.54.1 | `MIT` | Allowed | MIT only. | None |
| tokio-util 0.7.20 | `MIT` | Allowed | MIT only. | None |
| tracing 0.1.44 | `MIT` | Allowed | MIT only. | None |
| serde / serde_json 1.0 | `MIT OR Apache-2.0` | Allowed | Elect MIT. | None |

# Excluded
- **The agent loop.** Planning, prompt assembly, and model calls belong to
  `agent`. A gateway that reasons is the constraint violation this split exists
  to prevent.
- **A second policy engine or audit writer.** The gateway asks
  `fs-permission-gate`; it never decides access itself and never opens
  `audit/audit.log` directly.
- **Direct backend access.** A first-party server reaches the UI through
  `ui-action` / `ui-introspection`, never by opening AT-SPI in the host process.
- **Unauthenticated TCP.** The gateway is a filesystem-permission-protected Unix
  socket under `$XDG_RUNTIME_DIR`, not a port.
- **Restarting forever.** A server that fails `N` consecutive health checks is
  quarantined and its tools disappear; it is not retried in a tight loop.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| MCP SDK | `rmcp` | `=3.6.0` | Already the workspace pin; exact, because the transport contract moves between releases. Enabled features: `server`, `client`, `macros`, `transport-io`, `transport-async-rw`. `transport-child-process` stays off until child servers exist. |
| Runtime | `tokio` | 1.54.1 | Accept loop, per-call tasks, timeouts. |
| Cancellation | `tokio-util` | 0.7.20 | One token per call; a UI kill cancels in-flight calls rather than waiting for them. |
| Gateway transport | Unix domain socket, newline JSON-RPC | — | Same framing as the control channel; inspectable with `nc`/`jq`. |
| Endpoint | `$XDG_RUNTIME_DIR/automatron/mcp.sock` | — | Per-user, mode `0600`, removed on clean shutdown. |
| Namespacing | `server.tool` | — | Lowercase, stable; `ui.get_ui_tree`, `fs.read_file`, `shell.run`. |
| Serialization | `serde` / `serde_json` | 1.0 | Shared with `harness-ipc`. |
| Logging | `tracing` | 0.1.44 | `mcp-host` emits events only; the daemon owns the subscriber and writes to `stderr`. `stdout` is never used. |

# File & Folder Layout
```
crates/mcp-host/
  Cargo.toml
  CONTEXT.md
  src/lib.rs         ← McpHost facade: mount, catalog, call, prune_dead, unmount, shutdown
  src/registry.rs    ← ServerId, ToolKey, Registry: namespacing, catalog assembly, dispatch
  src/handle.rs      ← ServerHandle::InProcess over tokio::io::duplex
  src/gateway.rs     ← rmcp ServerHandler + Unix-socket accept loop (cfg(unix))
  src/policy.rs      ← PolicyHook, Decision, Risk, ToolCall, AllowListPolicy
  tests/gateway_conformance.rs ← 12 tests, incl. a real socket and a real rmcp client
```
`health.rs` does not exist yet; see the implementation notes for what that means.

# Setup Sequence
1. ✅ Add `crates/mcp-host` to the workspace; depend on the pinned `rmcp` and
   `harness-ipc`.
2. ✅ Implement `ServerHandle::InProcess`: spawn the first-party server with
   `rmcp::serve_server` over `tokio::io::duplex`, keep the client half, and
   prove `tools/list` and one call with a real `rmcp` client.
3. ⬜ Add `ServerHandle::Child`: spawn through `automatron-sandbox` via
   `TokioChildProcess`, read its declared tools, and pin them to the server id.
   Blocked on `process-wrap` (not in the offline registry) and `sandbox`.
4. ✅ Add `policy.rs` before exposing any mutating tool. A call without a policy
   decision is an `Internal` error, not an allow. The hook that lands today is
   `AllowListPolicy`; the daemon still owes the `FsPermissionGate` adapter.
5. ✅ Bind the gateway on `$XDG_RUNTIME_DIR/automatron/mcp.sock` with mode `0600`.
   Refuse to start if the path exists and still answers; remove it if it does not.
   The daemon also accepts `--mcp-socket <path>` for tests and odd environments.
6. ⬜ Register the six first-party servers. Only `ui` is mounted (allowlisted to
   its four read tools); `fs`, `shell`, memory, voice, and system utilities have
   no server crate yet, so there is nothing to mount.

# Why this shape
- **One catalog, one gate.** The agent connects once and sees every enabled
  tool. If each server were configured separately, the model would face six
  trust boundaries and the user would face six configurations — exactly the
  install friction the product cannot have.
- **In-process first-party servers.** They share the daemon's typed API and
  audit writer, and there is no IPC hop on the hot path. `tests/mcp_e2e.rs`
  already proves an `rmcp` client/server pair over a duplex.
- **Sandboxed children.** Third-party code is the only code that gets a process
  boundary, a filesystem view, and a fingerprint. The trust decision is made
  once, at registration, and shown on every mutation card.
- **The gateway blocks on consent.** A consenting call holds its task with a
  deadline; the UI can answer or time out. The caller receives
  `ConsentRequired` → `ConsentDenied` or the result, never an empty success.
- **Dynamic `tools/list`.** A crashed or quarantined server removes its tools
  and emits a `tool_event`; a stale catalog is how an agent calls a tool that
  no longer exists.

# Connections
- **Consumes:** `permission-decision` from `fs-permission-gate`; tool results
  from `ui-introspection`, `ui-action`, `file-command-exec`, `long-term-memory`,
  `voice`, and the system-utilities server; `input-action-result` transitively
  through `ui-action`.
- **Produces:** `mcp-tool-result` (the only payload the agent sees),
  `mcp-tool-catalog` (dynamic `tools/list`), and `tool-event` (lifecycle
  broadcast to the desktop UI).

# Open Questions
- None blocking. Provider and policy questions live on `agent` and
  `fs-permission-gate`; this module is a router either way.

# Implementation Notes
- **Names are the contract.** A tool id is `server.tool`, lowercase, and never
  contains a dot in either half. A rename is a breaking change for the agent's
  prompts and for any stored plan; version the server, not the tool name.
- **Every call has a deadline.** The default is 30 s for reads and 120 s for
  shell; a consent wait is excluded from the deadline and has its own timer.
- **Results are capped twice.** A byte cap and a node cap, applied before the
  result reaches the agent. An uncapped `get_ui_tree` is a token bomb.
- **Third-party results are labelled.** `untrusted: true` plus the server id
  and fingerprint travel with the result. The label is data; the agent's system
  prompt tells it what the label means.
- **A denial is typed.** `ConsentDenied`, `ServerUnavailable`, `ToolNotFound`,
  `Timeout`, `Cancelled`, and `Internal` are distinct codes. `ToolNotFound`
  after a crash is different from `ServerUnavailable` during a restart.

### Implementation status (2026-11-04)
Built, tested (12 conformance tests in `tests/gateway_conformance.rs`), and wired
into `automatron-harness`: in-process mounts, `server.tool` namespacing, routing,
policy refusal, prune-on-read catalog, per-call deadline, cancellation, tool
events, and the `0600` Unix socket with `AddrInUse` refusal for a live socket.

Deliberately not built yet, in the order they matter:

| Gap | Why it is not here |
|---|---|
| Child servers (`ServerHandle::Child`) | Needs `process-wrap` — absent from the offline registry — and the `sandbox` module. `transport-child-process` is disabled rather than half-enabled. |
| Health checks, restart backoff, quarantine | No `health.rs`. A crashed server is pruned from the catalog and stays gone; the operator remounts. |
| The real policy hook | The daemon mounts with `AllowListPolicy` (four `ui.*` read tools). `fs-permission-gate` is not yet reachable through `PolicyHook`; that adapter is a daemon change. |
| `tool_event` into the UI hub | `McpHost::with_event_sink` exists; nothing attaches a sink in `src/main.rs` yet, so events go nowhere. |
| HTTP servers | No remote MCP server ships. |

Two consequences worth stating plainly, because they look like bugs otherwise:

- Every `ui.*` call currently loops back through the daemon's own control socket
  (`AutomatronMcp` → `HarnessClient`). That is one extra IPC hop on the hot path;
  mounting the tool server on the in-process tree is the follow-up.
- The gateway itself is `cfg(unix)`. On Windows the registry, policy, and handle
  code compile; there is no socket.
