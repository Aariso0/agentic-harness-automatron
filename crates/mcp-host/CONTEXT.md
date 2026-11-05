# `crates/mcp-host` — The Connector

Hosts every MCP server the product ships and presents them as **one** MCP
endpoint on a Unix socket. The agent connects once, sees one catalog, and every
call passes one gate.

```
agent ──mcp.sock──► Gateway ──► Registry ──► first-party server (in-process)
                       │
                       └─ PolicyHook ──► fs-permission-gate (daemon)
```

---

## The two rules that are absolute here

1. **No policy hook, no host.** `McpHost::new` takes `Arc<dyn PolicyHook>`; there
   is no `Default`, no builder that leaves it unset, no "allow while developing".
   A call that reaches dispatch has a decision behind it, or it does not compile.
2. **A populated catalog is never trusted over a live transport.** `catalog()`
   and `dispatch()` both prune closed servers first. A dead server's tools leave
   the list before the agent can ask for them.

Everything else follows: the host routes, gates, and reports. It never reasons,
never calls a model, and never decides access itself.

---

## Layout

```
src/
├── lib.rs        McpHost: mount / catalog / call / prune_dead / unmount / shutdown
├── registry.rs   ServerId, ToolKey, Registry — namespacing, catalog, dispatch, prune
├── handle.rs     ServerHandle::InProcess over tokio::io::duplex
├── gateway.rs    the rmcp ServerHandler + the Unix-socket accept loop (unix only)
└── policy.rs     PolicyHook, Decision, Risk, ToolCall, AllowListPolicy
tests/
└── gateway_conformance.rs   12 tests, incl. a real socket and a real rmcp client
```

`handle.rs` deliberately has **one** variant. `Child` and `Http` are seams
described in the doc comment, not stubs in the enum: a variant with no
implementation is a promise, not a design.

---

## The call path, in order

1. `ToolKey::parse` — exactly one dot, lowercase server half. Anything else is
   `ToolNotFound`, never a fallback to a bare tool name.
2. `Registry::dispatch` — resolve to the live client half, pruning a closed
   server on the way. `ToolNotFound` (not in the live catalog) and
   `ServerUnavailable` (server exists, cannot answer) stay distinct.
3. `PolicyHook::authorize` — synchronous, no I/O. `Deny` returns a typed tool
   result and the server is never called.
4. `ToolEvent::Started`, then the call under a deadline and a cancellation token.
5. `ToolEvent::Finished` (with `ok`) or a typed error, always as
   `CallToolResult::structured_error` — the same shape `automatron-mcp` returns.

---

## What goes wrong here

| Place | The failure that actually happens |
|---|---|
| `registry.rs` | A duplicate id replaces a live mount, so a tool name silently changes owner. Refused instead. |
| `registry.rs` | `prune` keeps the catalog alive after a crash. `tools/list` is the only place the agent learns a tool is gone. |
| `lib.rs` | A denial returned as an empty success. Every error goes through `tool_error`. |
| `lib.rs` | `tokio::select!` cancellation racing the deadline: both are typed, neither is `Internal`. |
| `gateway.rs` | Binding over another harness's socket. An answering socket is `AddrInUse`; a silent one is stale and removed. |
| `gateway.rs` | Mode `0644` on the socket or `0755` on its directory. Filesystem permissions are the only authentication. |
| `handle.rs` | Truncating `tools/list` at the first page. `list_all_tools` follows `next_cursor`. |

---

## What is built, and what is not

Built and tested: in-process mounts, namespacing, routing, policy refusal,
dynamic catalog, per-call deadline, cancellation, tool events, the Unix-socket
gateway with `0600`, and `AddrInUse` refusal.

Not built, deliberately:

- **Child servers.** Needs `process-wrap` (absent from the offline registry) and
  the `sandbox` module. `transport-child-process` stays disabled until then.
- **HTTP servers.** No remote MCP server ships yet.
- **Health checks, restart backoff, quarantine.** A crashed server is pruned and
  stays gone; remounting is the operator's job today. There is no `health.rs`.
- **The real permission hook.** The daemon currently mounts with
  `AllowListPolicy` over four `ui.*` read tools. Wiring `FsPermissionGate` in
  front of mutations is the next step, and it is a daemon change, not a host one.
- **`tool_event` into the daemon's UI hub.** The sink exists on `McpHost`; the
  daemon does not yet attach one.

---

## Tests

`cargo test -p mcp-host --all-targets --locked`. The conformance file names each
claim: namespacing, routing, denial, allowlist, `ToolNotFound`, unmount, closed
handle, strict `ToolKey` parsing, timeout, cancellation, events, and a real
`rmcp` client over a real socket.
