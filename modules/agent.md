---
module: agent
status: drafted
consumes: [mcp-tool-catalog, mcp-tool-result, consent-request, harness-runtime]
produces: [agent-plan, agent-transcript, tool-event, model-status]
last-updated: 2026-11-03
---

# What it does
Runs the reasoning loop in its **own process** (`automatron-agent`): prompt and
plan, call tools through the MCP gateway, observe results, repeat. It is the only
component that calls a model or holds a provider credential. It never spawns a
server, never touches the permission gate, never writes the audit log, and never
sees a raw unbounded UI tree.

# In Use
- [rmcp](https://crates.io/crates/rmcp) — MCP client to the gateway. One
  connection for the session; `tools/list` cached until a `tool_event` says the
  catalog changed.
- [tokio](https://tokio.rs/) — the loop, timeouts, cancellation.
- [tokio-util](https://docs.rs/tokio-util/) — `CancellationToken` for a kill or a
  user cancel; in-flight calls are aborted, not awaited.
- [reqwest](https://crates.io/crates/reqwest) — planner HTTP. Two providers
  share one client: OpenAI-compatible chat completions and Anthropic messages.
- [keyring](https://crates.io/crates/keyring) — Secret Service on Linux. The key
  is read at session start and held in memory; it is never written to a config
  file, a log, a transcript, or the audit trail.
- [harness-ipc](https://docs.rs/serde/) — control-channel messages
  (`plan_update`, `grounding`, `transcript`, `tool_event`, `model_status`).
- [serde](https://serde.rs/) / [serde_json](https://docs.rs/serde_json/) —
  planner payloads and tool arguments.

### License audit
Checked 2026-11-03 against the crates.io registry API. Project model: **closed
source, commercial** (see `_shared/project-constraints.md` § Licensing).

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| rmcp 3.6.0 | `Apache-2.0` | Semi-usable | Apache only; include the license text. | Recorded in `_shared/NOTICE.md` |
| tokio 1.54.1 | `MIT` | Allowed | MIT only. | None |
| tokio-util 0.7.20 | `MIT` | Allowed | MIT only. | None |
| reqwest 0.13.5 | `MIT OR Apache-2.0` | Allowed | Elect MIT. | None |
| keyring 4.2.0 | `MIT OR Apache-2.0` | Allowed | Elect MIT. The Secret Service backend is a runtime D-Bus dependency, not a licence one. | None |
| serde / serde_json 1.0 | `MIT OR Apache-2.0` | Allowed | Elect MIT. | None |

The planner endpoints are the user's accounts under the user's own terms. The
product ships no vendor backend, so there is no provider-side data-processing
agreement to sign and no prompt or tool result to retain server-side.

# Excluded
- **The MCP host, the sandbox, the gate, and the desktop session.** The agent is
  a client of all four, never an owner.
- **Candidate enumeration.** `ui.candidates` is deterministic and lives in the
  harness. A model that both picks the shortlist and scores it has removed the
  control the shortlist exists to provide.
- **Free-form tool names and arguments.** A tool name must be in the cached
  `tools/list`; arguments are validated against the declared schema before the
  call is sent.
- **Coordinates.** The planner may choose a `node_id` from the candidate list
  and an action name. It may not emit an `(x, y)` click.
- **A disk fallback for the key.** No keyring means in-memory for the session,
  or planner-less local-only mode with a clear UI state — never plaintext on
  disk.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| Language | Rust | 1.88+ | Same workspace, same error and cancellation idioms as the harness. |
| MCP client | `rmcp` | `=3.6.0` | One SDK on both sides of the gateway. Feature `client`. |
| Runtime | `tokio` | 1.54.1 | Single-threaded loop with concurrent tool calls where safe. |
| Cancellation | `tokio-util` | 0.7.20 | Kill under 500 ms, including in-flight planner and tool calls. |
| Planner transport | `reqwest` (rustls) | 0.13.5 | Two adapters, one client: OpenAI-compatible and Anthropic. |
| Credential store | `keyring` | 4.2.0 | Secret Service on Linux. The desktop UI writes the entry today; the harness never sees the key. |
| Wire types | `harness-ipc` | workspace | Plan, grounding, transcript, and status messages are shared, not redefined. |
| Errors | `thiserror` | 1.0.x | **Do not bump to 2.x** (workspace baseline). |

# File & Folder Layout
```
crates/agent/
  Cargo.toml
  src/main.rs        ← binary bootstrap; no stdout except protocol output
  src/lib.rs         ← Agent facade: run(task), cancel(), status()
  src/loop.rs        ← plan → call → observe; budgets and stop conditions
  src/gateway.rs     ← MCP client, catalog cache, schema validation
  src/planner/mod.rs ← Planner trait: complete(messages, tools) -> Decision
  src/planner/openai.rs
  src/planner/anthropic.rs
  src/prompt.rs      ← system prompt, untrusted-content framing, budgets
  src/keys.rs        ← keyring read/write/clear; no disk fallback
  src/control.rs     ← control-channel client: plan, grounding, transcript
  tests/             ← scripted fake planner; 10-task fixture suite; kill test
```

# Setup Sequence
1. Read the key at startup: `keyring::Entry::new("automatron", "planner")`. If it
   is absent, start in local-only mode and emit `key_status: missing`; do not
   prompt on launch.
2. Connect to `$XDG_RUNTIME_DIR/automatron/mcp.sock`, call `tools/list`, and
   cache the catalog. Re-read it on every `tool_event` that reports a server
   change.
3. Build the system prompt with the catalog, the task, the memory briefing, and
   the untrusted-content rule. The prompt contains no credentials.
4. Run the loop: plan one step, call one tool, feed the result back. Stop at 40
   steps, 10 minutes, the token cap, or 3 consecutive failures — then ask.
5. On `ConsentRequired`, wait. On `ConsentDenied`, treat it as a normal branch:
   report the refusal and plan an alternative, never retry the same call.
6. On `kill` or `task_cancel`, cancel the token, abort in-flight calls, and emit
   `session_terminated` within 500 ms.

# Why this shape
- **The reasoner and the gate are different trust domains.** Keeping them in one
  process would let a prompt-injected tool result argue with the code that is
  supposed to refuse it. A typed MCP boundary is the point.
- **The key never crosses into the harness.** The gateway, a sandboxed server, a
  log, or an audit line that contains the key is an exfiltration path. Holding it
  in one process with no plaintext file fallback removes the path; the Secret
  Service entry is the only durable copy.
- **The planner proposes, the harness disposes.** The planner sees a closed
  candidate list and returns a choice; `ui.act` re-resolves the node and checks
  the revision. A stale or invented id becomes a typed error, not a wrong click.
- **Budgets are product behaviour.** An agent that loops forever on a failing
  tool is worse than one that stops and says what it tried.

# Connections
- **Consumes:** `mcp-tool-catalog` and `mcp-tool-result` through `mcp-host`;
  `consent-request` events; `harness-runtime` for the control channel.
- **Produces:** `agent-plan` (`plan_update`), `agent-transcript`, `tool-event`,
  and `model-status` for the desktop UI.
- **Interim owner:** `crates/agent` does not exist yet, so the desktop UI holds
  the keyring entry and makes the provider call itself
  ([D43](../docs/decisions/0043-the-desktop-ui-holds-the-provider-key-in-the-keyring-and-calls-the-provider.md)).
  The entry coordinates and the no-plaintext rule are unchanged, so this moves
  into the planner when the crate lands.

# Open Questions
Operator decisions, already surfaced in the build plan; none blocks this card:
1. Planner providers: both adapters are in scope. If only one is approved, drop
   the other adapter, not the interface.
2. Telemetry: default off. This card emits local status only.

# Implementation Notes
- **Tool arguments are schema-checked before dispatch.** A hallucinated field is
  rejected by the client with a typed error, so the model gets a correction it
  can act on instead of a server-side 500.
- **A denial is not an exception.** The transcript records "denied by user" with
  the tool and target; the next plan step sees it. Retrying an identical denied
  call is a bug.
- **No key in memory dumps.** Zero the key buffer on drop where the platform
  allows it; never `Debug`-print the key struct.
- **Planner timeouts are shorter than tool timeouts.** A planner call that has
  not started streaming in 20 s is retried once, then reported; the loop must
  not sit on a network hang.
- **Local grounding is optional.** The loop asks `model-runtime` for a score
  first; a missing or low-confidence model escalates to the planner. Planner-only
  must pass the same fixture suite.
