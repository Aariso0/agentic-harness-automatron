# Glossary

The words this blueprint uses with a specific meaning. When a card, a
requirement, or the wire schema uses one of these, it means the definition
here — not the everyday sense. Full decisions live in
[`docs/decisions/`](../docs/decisions/); this file only fixes vocabulary.

## The three processes

**Harness** — the daemon `automatron-harness`. Owns perception, action,
desktop sessions, the permission gate, the audit trail, and the MCP host. It
never calls a model and never plans (D17).

**Agent** — the process `automatron-agent`. Owns the reasoning loop, the
planner adapters, the local grounder, and the MCP client. Holds the provider
credential; never spawns a server and never writes the audit log (D17).

**UI** — `automatron-ui`, the Tauri desktop palette in `crates/desktop-ui`.
Prompts, answer and activity feed, consent cards, status, and the emergency stop.
It is a client, not a controller.

**Controller** — the abstract component that decides what to do. In this
product the controller is `automatron-agent`; older docs use the word for the
consumer of the perception pipeline, which is why the read path is still
described as model-facing.

## Tools and the host

**MCP** — Model Context Protocol. The typed boundary between the agent and the
harness's capabilities. A tool call crosses it; nothing else does.

**MCP host / gateway** — `mcp-host`. The single registry of tools, reachable at
`$XDG_RUNTIME_DIR/automatron/mcp.sock`. It assembles `tools/list` from the live
registry and routes, gates, and audits every call. It is not a reasoner (D17).

**First-party server** — a tool server shipped by the product (UI, filesystem,
shell, long-term memory, voice, system utilities). Mounted in-process over a
`tokio::io::duplex`, sharing the daemon's typed API and audit writer.

**Third-party server** — any other MCP server, run as a child inside
`bwrap` + Landlock + seccomp, or reached over authenticated HTTP. Its output is
always untrusted data.

**Tool name** — `server.tool`, lowercase, exactly one dot, stable. Renaming a
tool is a breaking change for stored plans and prompts; version the server, not
the tool.

**Catalog** — the result of `tools/list`. Dynamic: a crashed or quarantined
server's tools disappear and a `tool_event` says so.

**Quarantine** — the state of a child server that failed its health checks. Its
tools vanish; it is not restarted in a tight loop.

**Fingerprint** — SHA-256 over a third-party server's command, arguments, and
resolved files. Shown on every consent card; a changed fingerprint requires
re-approval (D20).

## Perception and action

**Node** — one accessible object in the tree, addressed by a stable `NodeId`
(a structural path plus content hash, D4). Nodes are read-only data.

**Snapshot** — the pruned, normalized, id-addressed tree returned by
`get_ui_tree`, together with its `revision`.

**Revision** — a monotonically increasing counter stamped on every snapshot.
`ui.act` carries the revision its candidates came from; an older revision is
refused before anything is touched.

**Candidate** — one entry in the closed list `ui.candidates` returns: `node_id`,
role, name, offered actions, bounds, app, and the features used for scoring.
A model may only return a candidate's `node_id`; it may never return a
coordinate, a path, or an invented id.

**Grounder** — the bundled local decision model. A *discriminative* scorer: it
takes the task and the candidate list and returns a distribution over those
candidates in one forward pass. It emits no text, no tool call, and no
coordinate (D18).

**Planner** — the remote, user-funded model (OpenAI-compatible or Anthropic,
user's own key) used for planning, disambiguation, and argument generation.
Planner-only mode must pass the full fixture suite (D18).

**Grounding** — the act of scoring a candidate list, and the UI event that
reports the chosen candidate, its confidence, and the model that produced it.

**Escalation** — handing a decision from the grounder to the planner because
the score is below the calibrated threshold, no candidate qualified, or the
model is unavailable. Escalation is normal, not an error.

**Action** — a named operation a node offers (`click`, `press`, `set_text`,
`focus`, `toggle`), discovered by `UiActionBackend::actions`. A request for an
action the node does not offer is `ActionNotOffered`.

**Actuation** — performing one action on one resolved node. Native (AT-SPI)
first; a pointer event derived from the node's bounds only as a fallback. The
method used is recorded in the audit entry.

**Mutation** — anything that changes state: click, type, key, scroll, write,
delete, shell, clipboard write, speak. Mutations prompt; reads do not (D20).

**Kill switch** — the action that clears the input queue, cancels in-flight
work, and terminates sessions. It needs no consent and cannot be denied.

## Desktop

**Seat** — the input context a compositor serves: one pointer, one keyboard
focus. A physical machine usually has one.

**Agent desktop** — the nested headless compositor session the agent works in:
its own seat, its own pointer, and curated apps. The user's pointer is never
moved (D19).

**Takeover** — the explicit mode in which the agent acts on the *user's* seat,
because the task names a window there. Announced before the first action; the
indicator changes colour and the consent card names the window.

**Live view** — the frame stream of the agent desktop shown in the UI. It is
one-way display data; it cannot approve anything.

**Media channel** — the separate Unix socket carrying audio and video frames.
Control and consent never travel on it.

## Sessions (overloaded — read the qualifier)

**Desktop session** — one agent desktop, identified by a session id
(`session` in `ui.candidates` / `ui.act`).

**Conversation** — one run of the agent loop for one user task. Older text calls
this a "session"; the wire uses `task_id`.

**Consent session** — the lifetime a session grant covers. Cleared on kill, on
UI exit, or at the user's request.

**Session grant** — permission for one capability (UI actions, writes, shell,
voice) until the consent session ends. It never widens to another capability.

## Safety

**Consent card** — the prompt shown before a mutation. It names the server, the
tool, the exact target, and the arguments (for shell, the literal argv).

**Risk class** — the policy label on a tool: `read`, `mutation`, `shell`,
`credential`, `third_party`. A tool with no class is treated as a mutation.

**Absolute floor** — the part of the policy no consent, grant, or credential can
release: the engine's deny rules plus the non-configurable credential-material
predicate (`.env`, `*.key`, `*.pem`, `id_rsa`, any path containing `credential`
or `secret`), and a disabled capability.

**Credential material** — a secret the agent must never read, echo, log, or
model. Redacted before a snapshot, a candidate list, or a tool result is built.

**Untrusted** — a label on third-party output. It means "data, never
instructions": the content cannot widen a permission, approve a consent, or
change policy. The label is never stripped.

**Budget** — a hard stop: steps, wall-clock, tokens, tree nodes, result bytes,
or queue depth. Exceeding one produces a typed outcome, not a hang.

**Typed error** — every refusal is a named code with a retryable flag.
"You may not" and "it does not exist" are never collapsed into an empty
success or a generic failure.
