# 0022: Model-facing MCP server uses rmcp

- Status: accepted
- Date: 2026-10-22

## Context

The harness had no model-facing transport. `src/ipc/` is the Qt UI protocol
over a Unix socket or Windows named pipe, and it is not MCP. The product's
capability groups are meant to be callable by the controller, so something has
to speak MCP.

Two questions were open: which MCP stack to use, and where the tree state
lives. The tree state must stay in the daemon; a second owner would split the
cache, the revision counter, and the audit trail.

## Decision

Use `rmcp`, the official Rust MCP SDK, pinned exactly at `=3.6.0`, to build
`automatron-mcp` as a stdio server. The server is a stateless client of the
running daemon. It owns no cache, no revision counter, no backend, and no
permission logic. `stdout` carries MCP JSON-RPC only; logs go to `stderr`.

## Alternatives considered

- **Hand-rolled JSON-RPC 2.0 server.** Rejected after the first draft: the
  official SDK already derives tool schemas from the argument structs and maps
  typed errors onto MCP error payloads.
- **Python SDK or FastMCP.** Rejected because it would make Python a runtime
  dependency of a shipped C++/Qt6 and Rust desktop product.
- **Another Rust MCP crate.** Rejected because it has far less adoption than
  the official SDK.

## Consequences

- The exact pin is deliberate: the SDK ships breaking changes often.
- `rmcp` pulls `thiserror` 2.0 transitively while the direct dependency stays
  at `1.0.x`. Cargo allows both; nothing is force-upgraded.
- The MCP specification version in use is `2026-07-28` (SEP-2106). Read it
  before pinning wire shapes.
- The daemon must outlive its clients; otherwise the MCP server only works while
  the UI happens to be connected. That was fixed by the multi-client IPC work.
- The next capability group is a new tool entry, not a redesign.
