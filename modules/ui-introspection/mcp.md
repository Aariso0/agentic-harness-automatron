---
name: mcp
description: Model-facing MCP server over stdio; a stateless client of the harness daemon's request/response channel.
status: implemented
last-updated: 2026-10-23
consumes: [harness-runtime, ui-state-snapshot]
produces: [mcp-tool-result]
---

# Module: mcp

## Responsibility

Expose the harness's read-only UI tools to an MCP client (the controller) over
**stdio**. This module is a translator, not an owner: it owns no cache, no
revision counter, no tree logic, no accessibility backend, and no permission
logic. It serializes a tool call into a `UiRequest`, sends it to the running
harness daemon over the existing newline-delimited JSON IPC, and returns the
daemon's `UiResponse` or typed `WireError`.

The daemon owns the cache and the audit trail. If the MCP server kept its own
tree, two processes would disagree about what is on screen and the single-writer
audit invariant would break. The MCP server therefore **connects per call** and
survives a daemon restart.

## Tools

| Tool | Parameters | Returns | Notes |
|---|---|---|---|
| `get_ui_tree` | `root_id?: string`, `include_collapsed?: bool` | `UITreeNode` | Whole desktop by default; scoped and re-rooted when `root_id` is set. Expensive. |
| `find_element` | `query: string`, `limit?: usize`, `root_id?: string` | `FindResult` (`{revision, coord, nodes, matched, report}`) | Selector lookup; matches plus ancestors. Can be scoped to a subtree (`root_id`) to avoid scanning the whole desktop. Preferred over a full dump. |
| `invalidate` | — | `{revision}` | Drops the cached snapshot; call after any action that may have changed the screen. |
| `doctor` | — | `DoctorReport` (`{ok, checks[]}`) | Reports each platform/backend prerequisite. |
| `get_session_status` | — | `{running, ui_attached, scope[]}` | Read-only lifecycle snapshot from the daemon. |

The model never chooses the walk budget. `TreeBudget` is owned by the harness
and applied by `UiService`; the tool schemas deliberately omit `max_nodes`,
`max_depth`, `deadline`, and `max_off_screen`.

Every failure is a **structured error**, not an empty success: the MCP result
sets `isError: true` and carries `{code, message, retryable, detail?}`. A
malformed selector is `InvalidQuery`; a missing daemon is `BackendUnavailable`
with a retry hint naming `cargo run --bin automatron-harness`; a wedged daemon is `Timeout`
(retryable).

## Exact Stack

| Concern | Choice | Version | Why |
|---|---|---|---|
| MCP SDK | `rmcp` | `=3.6.0` | Official Rust SDK. Pinned exactly: the model-facing transport contract changes between releases, and 69 versions shipped in 19 months. |
| Features | `server`, `macros`, `transport-io` | — | `server` brings `schemars`; `macros` generates the tool router and handler; `transport-io` is stdio. |
| Async runtime | `tokio` | 1.36+ | `#[tokio::main]`, stdio transport, socket, timeout. |
| Wire types | `harness-ipc` | workspace | `UiRequest` / `UiResponse` / `WireError` are shared with the daemon; a change fails both ends. |
| Serialization | `serde` / `serde_json` | 1.0 | MCP content and newline-delimited IPC. |
| Schema | `schemars` (via `rmcp`) | 1.2.3 transitive | Input schemas generated from the parameter structs. |

`rmcp` pulls `thiserror` 2 transitively. The harness's direct `thiserror`
stays at 1.0.x: the pin describes the measured security baseline, not a
transitive dependency.

## Why this shape

- **Stateless translator.** No local cache means no split-brain UI state. No
  local revision means the revision is always the daemon's. No backend means
  only the daemon touches the platform accessibility API.
- **Stdio is the MCP transport.** `stdout` is reserved for JSON-RPC; every log,
  including startup and connection failures, goes to `stderr`. A stray
  `println!` corrupts the protocol.
- **Request ids survive broadcasts.** The daemon broadcasts consent prompts,
  state changes, and tool events to every client. The MCP client skips any
  message whose `id` is not its own; it does not assume the next line is the
  answer.
- **One daemon, many clients.** The Qt UI and the MCP server connect
  concurrently. Consent prompts are broadcast to all clients and any client may
  answer; the pending map is keyed by request id. A kill switch stops the
  session while the daemon remains available for resume and read-only status.
- **The daemon outlives its clients.** A client disconnect ends only that
  client's task. The accept loop stops on SIGINT (or a listener failure), not on
  the last disconnect.

## File & Folder Layout

```
crates/
  mcp/
    Cargo.toml
    src/lib.rs       ← HarnessClient, AutomatronMcp, tool params, error mapping
    src/main.rs      ← stdio bootstrap; stderr logging only
  harness-ipc/       ← UiRequest, UiResponse, WireError (shared with daemon)
src/ipc/
  mod.rs             ← multi-client accept loops, broadcast hub, per-client tasks
  protocol.rs        ← UiMessage::Request / HarnessMessage::Response|ResponseError
  ui.rs              ← UiService: the one Introspector
tests/mcp_e2e.rs     ← real rmcp client → MCP server → real daemon → fixture
```

## Setup Sequence

1. Start the daemon: `cargo run --bin automatron-harness` (add
   `--pipe-name <path>` to move the socket, `--ui-backend none` to disable UI
   tools). The default endpoint is `/tmp/automatron-harness.sock` on Unix and
   `\\.\pipe\automatron-harness` on Windows.
2. Point the MCP server at that endpoint with
   `AUTOMATRON_HARNESS_SOCKET=<path>`; it falls back to the default.
3. Launch `cargo run --bin automatron-mcp` as an MCP stdio server from the
   controller's configuration. The daemon must already be running; this server
   does not spawn it.
4. Call `doctor` first. Then `find_element` for targeted lookups and
   `get_ui_tree` only when the whole screen is genuinely needed.
5. Tests: `cargo test -p automatron-mcp` (schema/error unit tests) and
   `cargo test --test mcp_e2e` (the full path, including a malformed selector
   and a client reconnect). The layer-by-layer procedure, including a raw
   socket client and model wiring, is [`docs/testing.md`](../../docs/testing.md).

## Connections

- **Consumes:** `harness-runtime` (the daemon's IPC channel) and
  `ui-state-snapshot` (the `UITreeNode` / `FindResult` payloads).
- **Produces:** `mcp-tool-result` — MCP structured content for the controller.

## Excluded

- Does not open an accessibility backend, walk a tree, prune, or address nodes.
- Does not cache a snapshot, mint a revision, or write an audit record.
- Does not make a permission decision. Tool calls are read-only; any future
  action tool must route through `fs-permission-gate` and `virtual-input`.
- Does not spawn or supervise the daemon. That is `session-lifecycle`'s job;
  the daemon is started by the desktop application or with
  `cargo run --bin automatron-harness`; MCP does not spawn it. The
  `get_session_status` tool is read-only, while stop/resume controls are sent by
  the desktop UI over the control-message channel.

## Implementation Notes

- **The client is per call.** `HarnessClient::call` connects, writes one
  newline-delimited `{"type":"request","id":…,"request":{…}}`, reads until the
  matching `response`/`response_error`, and disconnects. A 15 s timeout turns a
  wedged daemon into a retryable error.
- **Error decoding is explicitly typed.** The `response_error` branch decodes
  `WireError`; without the explicit type the shared return type would infer
  `UiResponse` and report a confusing "missing field `method`".
- **The e2e test is the proof.** `tests/mcp_e2e.rs` starts the real daemon on a
  real socket, serves the MCP server over an in-memory duplex, and calls the
  tools with a real `rmcp` client. It asserts the exact tool list, a whole-tree
  read, a selector hit, a malformed-selector `isError`, invalidation, `doctor`,
  session status, and a second client after the first disconnects.
- **`UiResponse` is tagged by `method`.** The MCP server matches the response
  variant it expects for each tool; a mismatch is an `Internal` error rather
  than a silently wrong payload.

## License

`LicenseRef-Proprietary` (closed-source commercial), inherited from the
workspace. See [`LICENSE`](../../LICENSE).
