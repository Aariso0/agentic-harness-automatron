# 0017: The harness hosts the MCP servers; a separate agent process reasons

- Status: accepted
- Date: 2026-11-04

## Context

_Settled by: "No Logic in Harness" + install-and-run._

- **It preserves the written constraint.** "No logic in harness" is not a
  style note: a reasoner in the same address space as the gate can be argued
  with in-process. A typed MCP boundary is what makes refusal structural.
- **It makes the product install-and-run.** Pointing users at Claude Desktop
  or Cursor means asking them to configure servers and keys, which the product
  cannot require. One endpoint, started by the package, is part of the product.
- **Sandboxing, consent, and audit stay in one place.** The agent spawns no
  process, writes no audit record, and holds no policy. It calls tools.

## Decision

The product is three processes:

1. **`automatron-harness`** owns execution and the gate: permission engine,
   audit, perception and action backends, desktop sessions, and the **MCP
   host/gateway**. It never calls a model.
2. **`automatron-agent`** owns reasoning: the loop, the planner adapters, the
   local grounder, and the MCP **client**. It holds the provider credential;
   the harness never sees it.
3. **The Qt UI** stays a thin client: prompts, audio, consent cards,
   transcript, plan/tool feed, and the live view of the agent desktop.

The harness exposes **one aggregated MCP endpoint** at
`$XDG_RUNTIME_DIR/automatron/mcp.sock`, with tools namespaced `server.tool`.
First-party servers are mounted **in-process** over `tokio::io::duplex` — the
pattern `tests/mcp_e2e.rs` already proves. Third-party servers run as
sandboxed children or, optionally, remote HTTP. The stdio `automatron-mcp`
binary becomes an adapter over the same registry for external clients.

## Alternatives considered

- **Loop inside `automatron-harness`.** Simplest process model, one socket.
  Rejected: contradicts the constraint and puts the reasoner beside the gate.
- **Loop in the Qt UI.** No new binary, but C++ would own prompting, routing,
  and model clients, and the UI would become the controller.
- **External MCP client.** Zero host work, but the user configures servers and
  keys — rejected by the install-and-run requirement.
- **Agent as the MCP host.** Moves the security boundary into the reasoner and
  duplicates session state the harness already owns.

## Consequences

- Two new workspace members (`mcp-host`, `agent`), outside the gate's module
  graph.
- The harness must serve UI and agent concurrently. That is already true:
  `src/ipc/mod.rs` accepts in a loop and spawns a task per client.
- A call that needs consent blocks in the gateway until the UI answers and
  returns `ConsentRequired`/`ConsentDenied`, never an empty success.
- Candidate enumeration stays deterministic and in the harness, so hosting
  tools did not turn the harness into a reasoner.

**What would change our mind.**

Nothing about the split. What could change is the transport: if the agent ran
in the UI process, the split would need a different boundary, and that is a
different product.
