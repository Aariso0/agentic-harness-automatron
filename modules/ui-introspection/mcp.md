---
module: mcp
status: implemented
consumes: [mcp-tool-catalog, mcp-tool-result]
produces: [mcp-tool-result]
last-updated: 2026-11-03 (v1 stdio server shipped with four read-only tools; gateway adapter designed, not built)
---

# What it does
Publishes the harness's MCP gateway over **stdio** as `automatron-mcp`, for
external MCP clients and for debugging. It is an adapter: it connects to the
gateway socket once, forwards `tools/list` and `tools/call`, and returns the
gateway's result or typed error. It owns no registry, no cache, no policy, and no
backend. The card describes the v2 adapter; the binary today still serves the
four read-only tools over stdio.

> The product's own agent does **not** use this binary; it connects to the
> gateway directly. This exists so a stock MCP client — or a developer with
> `jq` — can call the same tools without a second implementation.

# In Use
- [rmcp](https://crates.io/crates/rmcp) — MCP server over stdio on the front,
  MCP client over the gateway socket on the back. `=3.6.0`.
- [tokio](https://tokio.rs/) — duplex forwarding between the two transports.
- [harness-ipc](https://docs.rs/serde/) — `WireError` and the consent types;
  the adapter never invents a second error vocabulary.
- [serde](https://serde.rs/) / [serde_json](https://docs.rs/serde_json/) —
  JSON-RPC payloads and newline framing.
- [tracing](https://docs.rs/tracing/) — `stderr` only.

### License audit
Checked 2026-11-03.

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| rmcp 3.6.0 | `Apache-2.0` | Semi-usable | Apache only; include the license text. | Recorded in `_shared/NOTICE.md` |
| tokio 1.54.1 | `MIT` | Allowed | MIT only. | None |
| tracing 0.1.44 | `MIT` | Allowed | MIT only. | None |
| serde / serde_json 1.0 | `MIT OR Apache-2.0` | Allowed | Elect MIT. | None |

# Excluded
- **A second registry.** The adapter asks the gateway for `tools/list`; it never
  reads server manifests or spawns a server.
- **A cache or a revision counter.** Both belong to the daemon. The adapter
  forwards the revision it receives.
- **Connecting per call.** The adapter holds one gateway connection for the life
  of the stdio session; a per-call reconnect would lose the catalog and the
  consent context.
- **`stdout` logging.** `stdout` carries JSON-RPC only. A stray `println!`
  corrupts the protocol.
- **A permission decision.** Consent is the gateway's, which asks the UI. The
  adapter forwards `ConsentRequired` and waits.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| MCP SDK | `rmcp` | `=3.6.0` | Same SDK as the gateway; one transport contract. |
| Features | `server`, `client`, `macros`, `transport-io`, `transport-async-rw` | — | stdio in, Unix socket out. |
| Runtime | `tokio` | 1.54.1 | Duplex forwarding and deadlines. |
| Wire types | `harness-ipc` | workspace | Shared errors and consent payloads. |
| Framing | newline-delimited JSON | — | Same as the gateway and the control channel. |

# File & Folder Layout
```
crates/mcp/
  Cargo.toml
  src/lib.rs       ← AutomatronMcp: tools/list + tools/call passthrough
  src/main.rs      ← stdio bootstrap; stderr logging only
  src/gateway.rs   ← client connection to $XDG_RUNTIME_DIR/automatron/mcp.sock
tests/mcp_e2e.rs   ← real rmcp client → adapter → gateway → fixture server
```

# Setup Sequence
1. Read the gateway endpoint from `AUTOMATRON_MCP_SOCKET`, falling back to
   `$XDG_RUNTIME_DIR/automatron/mcp.sock`.
2. Connect and keep the connection. If the gateway is down, start anyway and
   return `ServerUnavailable` on `tools/list`; a client restart loop is worse than
   a typed error.
3. Serve stdio with `rmcp`. `tools/list` forwards the gateway catalog verbatim
   (names already namespaced `server.tool`). `tools/call` forwards the name and
   arguments unchanged.
4. Map gateway errors to MCP results with `isError: true` and the structured
   `{code, message, retryable, detail?}` body.
5. On stdin EOF, close the gateway connection and exit 0. On a gateway disconnect,
   return `ServerUnavailable` and exit; the client owns reconnection.

# Why this shape
- **One implementation of every tool.** The gateway is the only registry and the
  only policy point. An adapter that duplicated tool definitions would drift on
  the first schema change.
- **stdio is still the external contract.** MCP clients expect it. The adapter is
  how the product stays compatible without asking the user to configure six
  servers.
- **The internal agent skips the adapter.** One less process and one less JSON
  hop on the hot path.
- **Errors stay typed.** A missing gateway, a denied call, and a crashed server
  are different codes; collapsing them into an empty result is the failure mode
  the protocol forbids.

# Connections
- **Consumes:** `mcp-tool-catalog` and `mcp-tool-result` from `mcp-host`.
- **Produces:** `mcp-tool-result` to the external MCP client over stdio.

# Open Questions
None.

# Implementation Notes
- **Tool names pass through unchanged.** The gateway already namespaces them; a
  second prefix would produce `server.server.tool`.
- **The adapter is stateless about consent.** A `ConsentRequired` result is
  returned as-is; the client is expected to surface it. For an external client
  with no UI, the gateway's timeout denies.
- **Keep the old four tools working.** `get_ui_tree`, `find_element`,
  `invalidate`, and `doctor` remain reachable as `ui.get_ui_tree` etc.; the
  alias `get_ui_tree` is accepted for one release, then removed.
- **The e2e test is the proof.** It starts the real gateway, mounts a fixture
  first-party server in-process, connects a real `rmcp` client to the adapter,
  and asserts the catalog, a call, a denial, and a gateway restart.
