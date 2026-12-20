# Harness IPC Protocol

The contract between the harness daemon (`automatron-harness`) and any client:
the desktop UI (`automatron-ui`), the MCP server (`automatron-mcp`), or a
debugging tool. The payload types live in
[`crates/harness-ipc`](../../crates/harness-ipc/src/lib.rs); the envelope lives in
[`src/ipc/protocol.rs`](../../src/ipc/protocol.rs). Change a type and both ends must
compile.

This document describes the **daemon** channel. The model-facing MCP surface is
the read-only operations in §9 wrapped in MCP tool results; the v2 gateway, the
mutation tools (`ui.candidates`, `ui.act`), the generic consent card, and the
media channel are §12-§18. Everything in §1-§11 remains valid: v2 is additive.

---

## 1. Transport and endpoint

| Platform | Transport |
|---|---|
| Linux, macOS | Unix domain socket |
| Windows | Named pipe |

| Platform | Default endpoint |
|---|---|
| Unix | `/tmp/automatron-harness.sock` |
| Windows | `\\.\pipe\automatron-harness` |

That `/tmp` path is the **development default**. A packaged build binds
`$XDG_RUNTIME_DIR/automatron/ui.sock` (mode `0600`, directory `0700`) because the
socket is per-user and must not be reachable by other users on a shared machine;
see §12. The wire format is identical; only the path and its permissions change.

Override the endpoint with `--pipe-name <path>` on the daemon. The MCP server
reads `AUTOMATRON_HARNESS_SOCKET`; it does not accept a CLI endpoint.

The daemon creates the socket. It removes a stale file at its own path at
startup, then binds. A client that finds a socket but gets `ECONNREFUSED` should
report it and retry; it must not unlink a socket it has not proved is dead.

The daemon is **multi-client**. The desktop UI and the MCP server may be connected
at the same time. A client disconnect ends only that client's task; the accept
loop stops on SIGINT or a listener failure.

The desktop UI probes its candidates in this order: explicit `--socket`, then
`AUTOMATRON_HARNESS_SOCKET`, then `$XDG_RUNTIME_DIR/automatron/ui.sock`, then the
development default. It spawns the sibling harness only when none is live. The
full contract is in [`desktop-ui.md`](../features/desktop-ui.md).

---

## 2. Framing

**One JSON object per line** (newline-delimited JSON, UTF-8). There is no length
prefix and no separate handshake.

- A writer must terminate every message with `\n` and must not embed a raw
  newline in the JSON.
- A reader accumulates bytes and splits on `\n`; a partial line is buffered.
- The snapshot is the only large message. JSON is chosen so `nc` and `jq` can
  inspect the channel when debugging.

---

## 3. Envelope

### Request

```jsonc
{"type":"request","id":"mcp-1234-7","request":{"method":"get_ui_tree","include_collapsed":false}}
```

| Field | Type | Meaning |
|---|---|---|
| `type` | `"request"` | Discriminator. |
| `id` | string | Client-assigned, unique per client. Echoed verbatim. |
| `request` | object | A `UiRequest`, tagged by `method`. |

### Success response

```jsonc
{"type":"response","id":"mcp-1234-7","result":{"method":"get_ui_tree","tree":{…}}}
```

`result` is a `UiResponse`, tagged by the same `method`. A response for a
different method is a wiring bug, not a success.

### Failure response

```jsonc
{"type":"response_error","id":"mcp-1234-7",
 "error":{"code":"InvalidQuery","message":"…","retryable":false}}
```

**A failure is never an empty success.** "Extraction failed" and "there is
nothing there" must stay distinguishable (§6).

### Broadcasts

Consent prompts, state changes, and tool events are broadcast to **every**
connected client. They carry no request `id` and are not responses. A client
must skip any message whose `id` is not its own; it must not assume the next
line is the answer.

---

## 4. Methods

### `get_ui_tree`

```jsonc
{"type":"request","id":"1","request":{"method":"get_ui_tree"}}
{"type":"request","id":"2","request":{"method":"get_ui_tree","root_id":"0.3.1"}}
{"type":"request","id":"3","request":{"method":"get_ui_tree","include_collapsed":true}}
```

| Param | Type | Default | Meaning |
|---|---|---|---|
| `root_id` | string \| null | `null` | `null` = desktop root. Otherwise scope to that structural path. The response re-roots at the requested node and its ids start at `0`. |
| `include_collapsed` | bool | `false` | Walk children of collapsed containers. Default `false` (R8.2). |

**Returns:** `{ "method": "get_ui_tree", "tree": UITreeNode }` — see
[`schema.md`](schema.md).

The default whole-tree snapshot is cached. A scoped or collapsed-inclusive walk
is **not cached** and still advances the revision; it must not poison the
default entry.

### `find_element`

```jsonc
{"type":"request","id":"4","request":{"method":"find_element","query":"button[name='Save']"}}
{"type":"request","id":"5","request":{"method":"find_element","query":"text_field[name^='Search']","limit":5}}
{"type":"request","id":"6","request":{"method":"find_element","query":"button[name*='Play']","root_id":"0.1@abc123"}}
```

| Param | Type | Default | Meaning |
|---|---|---|---|
| `query` | string | *required* | Selector (§5). |
| `limit` | number | 50 | Maximum matches. `0` is unlimited. |
| `root_id` | string \| null | `null` | Scope the search to a subtree (e.g. a Chrome window/tab). Without it the whole desktop is searched. |

**Returns:** `FindResult`:

```jsonc
{
  "revision": 42,
  "coord":    { /* CoordSpace */ },
  "nodes":    [ /* WireNode[]: matches AND their ancestors */ ],
  "matched":  ["0.3.1@f9a2c1"],
  "report":   { /* WalkReport */ }
}
```

`matched` is the subset of `nodes` that actually matched; the rest of `nodes`
is the ancestor chain. An empty `matched` array is a legitimate success: the
selector was valid and matched nothing. A syntax error is `InvalidQuery` and is
never reported as an empty result.

`find_element` always walks the live tree, advances the revision, and does not
write the cache.

### `invalidate`

```jsonc
{"type":"request","id":"6","request":{"method":"invalidate"}}
```

Drops the cached snapshot and advances the revision.

**Returns:** `{ "method": "invalidate", "revision": 43 }`.

### `doctor`

```jsonc
{"type":"request","id":"7","request":{"method":"doctor"}}
```

Reports platform and backend prerequisites.

**Returns:** `{ "ok": true, "checks": [ {"name":"…","ok":true,"detail":"…"} ] }`.

`ok` means the diagnostic **ran**, not that every check passed. Read the
individual `checks` entries.

### `ping`

```jsonc
{"type":"request","id":"8","request":{"method":"ping"}}
{"type":"response","id":"8","result":{"method":"pong"}}
```

Liveness check. Does not touch the cache or the revision.

---

## 5. Selector grammar

CSS-like, evaluated left to right over the tree. Roles use the normalized
snake_case vocabulary; `text field`, `text-field`, and `text_field` are the same
token.

```text
button
button[name='Save']
text_field[name^='Search']
text_field[name*='email']
text_field[name$='Login']
window > button
window button
button:nth(2)
```

| Form | Matches |
|---|---|
| `role` | Node role equals `role`. `*` matches any role. |
| `[id='x']` | Node id equals `x`. |
| `[name='x']` | Exact accessible name. |
| `[name^='x']` | Name starts with `x` (case-insensitive). |
| `[name*='x']` | Name contains `x` (case-insensitive). |
| `[name$='x']` | Name ends with `x` (case-insensitive). |
| `a > b` | `b` is a direct child of `a`. |
| `a b` | `b` is any descendant of `a`. |
| `:nth(n)` | Keep the `n`-th match in document order (1-indexed, final compound only). |

Multiple attribute predicates are ANDed. Adjacent selectors require either `>`
or whitespace; `ab` is a syntax error, not a role plus a predicate.

The parser reports `span: [offset, length]` and a short `near` excerpt. The
daemon flattens that into `WireError.detail`, a human-readable string.

---

## 6. Error codes

```jsonc
{"code":"InvalidQuery","message":"invalid query syntax at [7, 4]: button[name=",
 "retryable":false,"detail":"[7,4] near \"buton[name=]\""}
```

| Code | Retryable | Meaning |
|---|---|---|
| `BackendUnavailable` | ✅ | The accessibility layer could not be reached. On a headless CI run, start with `--ui-backend fixture`; on macOS, check permissions. Run `doctor`. |
| `PermissionDenied` | ❌ | The OS refused access (e.g. an ungranted privacy permission). |
| `Timeout` | ✅ | A *backend call* exceeded the deadline. A walk budget cut is not this error; see `WalkReport.cutoff`. |
| `UnsupportedPlatform` | ❌ | No backend for this OS. |
| `BudgetExceeded` | ✅ | The request asked for a budget the walker cannot satisfy. |
| `ElementStale` | ✅ | A structural target no longer exists. The walker skips and counts such nodes; this surfaces the case where it reaches the caller directly. |
| `InvalidQuery` | ❌ | Selector syntax error. |
| `InvalidArgument` | ❌ | A well-formed parameter with a wrong value, e.g. a `root_id` from a different snapshot. |
| `Internal` | ❌ | A bug. `detail` should carry enough context to reproduce. |

`retryable` is a **hint, not a policy**. The caller decides.

---

## 7. `revision`

Every successful response that carries nodes includes a monotonically increasing
`revision`.

- It advances when the tree is rebuilt, when a find runs, and when the cache is
  invalidated.
- A caller can determine whether a held snapshot is current by comparing
  revisions.
- A cached `get_ui_tree` may return a revision older than the latest find,
  because finds advance the counter without writing the cache. `invalidate` is
  the explicit refresh.

Staleness must be detectable; a caller acting on a moved screen is the failure
this field prevents.

---

## 8. Versioning

The daemon announces its protocol in the `hello` message (§12) and clients
ignore fields and message types they do not know. The change rules are:

- Adding an **optional** request field, a message type, or a method is a minor
  change.
- Removing or renaming a field, or changing a meaning, is a **major** change.
- `UiRequest` / `UiResponse` / `WireError` are the shared types. If they change,
  both the daemon and `automatron-mcp` must be rebuilt together — the compiler
  is the version check.

---

## 9. MCP mapping

`crates/mcp` exposes the gateway catalog over stdio. It is an adapter: one
gateway connection, `tools/list` forwarded verbatim, `tools/call` forwarded
unchanged. The v1 tool names remain reachable as `ui.get_ui_tree`,
`ui.find_element`, `ui.invalidate`, and `ui.doctor`; the bare names are accepted
for one release as aliases.

| MCP tool | Gateway tool | Notes |
|---|---|---|
| `ui.get_ui_tree` | `ui.get_ui_tree` | `root_id`, `include_collapsed` |
| `ui.find_element` | `ui.find_element` | `query`, `limit`, `root_id` |
| `ui.invalidate` | `ui.invalidate` | — |
| `ui.doctor` | `ui.doctor` | — |
| `ui.candidates` | `ui.candidates` | §13 — the closed list a model may choose from |
| `ui.act` | `ui.act` | §14 — a node and an action, never a coordinate |

A `WireError` becomes an MCP result with `isError: true` and the error body as
structured content. A success becomes `isError: false` plus the structured
payload. `stdout` is JSON-RPC only; logs go to `stderr`.

The model does not choose the walk budget. `TreeBudget` is owned by the daemon.

---

## 10. Reference client

```python
import json, socket

def call(sock, request_id, request):
    sock.sendall((json.dumps({
        "type": "request", "id": request_id, "request": request,
    }) + "\n").encode())

    buffer = b""
    while True:
        while b"\n" not in buffer:
            chunk = sock.recv(65536)
            if not chunk:
                raise RuntimeError("daemon closed the connection")
            buffer += chunk

        line, _, buffer = buffer.partition(b"\n")
        message = json.loads(line)

        # Broadcasts (state changes, consent prompts, tool events) carry no
        # request id. A client that assumes "next line is my answer" reads one
        # as a response and fails on its first call.
        if message.get("id") != request_id:
            continue

        if message["type"] == "response_error":
            raise RuntimeError(
                f"{message['error']['code']}: {message['error']['message']}"
            )
        return message["result"]

with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
    s.connect("/tmp/automatron-harness.sock")

    tree = call(s, "1", {"method": "get_ui_tree"})
    hits = call(s, "2", {"method": "find_element", "query": "button[name='Save']"})
    for node_id in hits["matched"]:
        node = next(n for n in hits["nodes"] if n["i"] == node_id)
        print(node["r"], node["n"], node["b"])
```

The loop skips every message whose `id` is not its own. That is not optional:
the daemon broadcasts `state_change` to every client on connect, so a client
that treats the next line as its answer fails on its first call. The MCP server
applies the same rule in `crates/mcp/src/lib.rs`.

---

## 11. What the protocol deliberately does not have

| Not present | Why |
|---|---|
| Change subscriptions | Polling with `revision` is the interim. Streaming would add a failure mode without removing one. |
| Batching | `get_ui_tree` is already the expensive call. |
| Streaming / partial responses | Truncation is reported in one shot with a `WalkReport`. |
| Action methods on this channel | The daemon's `UiRequest` channel is **read-only**. `ui.act` is an MCP gateway tool (§14), routed to `ui-action` after the gate; it is never a `UiRequest`. An action issued from the read path would sit outside the kill queue's reach. |
| A caller-chosen walk budget | The daemon owns `TreeBudget`; a model cannot ask for an unbounded walk. |

---

# Part II — v2 (additive)

Everything below is additive. A v1 client keeps working by ignoring the new
message types and fields, and the daemon's `UiRequest` channel stays read-only.

## 12. Hello and protocol version

The daemon broadcasts `hello` to every client immediately after accept, before
any request is answered:

```jsonc
{"type":"hello","protocol":2,"daemon":"automatron-harness","version":"1.4.0",
 "endpoints":{"control":"…/ui.sock","mcp":"…/mcp.sock","media":"…/media.sock"},
 "capabilities":["ui.read","ui.act","voice","desktop"]}
```

| Field | Type | Meaning |
|---|---|---|
| `type` | `"hello"` | Discriminator. |
| `protocol` | number | Protocol major. `2` adds Part II; `1` is the pre-hello wire. |
| `daemon` | string | Binary name, for logs. |
| `version` | string | Product version, not the protocol version. |
| `endpoints` | object | Absolute paths for the three sockets. |
| `capabilities` | string[] | What this build can serve; a missing `ui.act` is a read-only build. |

A client **must** ignore unknown fields and unknown message types (log once, do
not crash). A client that requires a capability checks it here and disables the
corresponding UI affordance; it does not probe by calling.

Endpoints, all under `$XDG_RUNTIME_DIR/automatron/`, mode `0700` on the
directory and `0600` on the sockets:

| Socket | Carries | Framing |
|---|---|---|
| `ui.sock` | control: `UiRequest`/`UiResponse`, consent, state, plan, transcript | newline JSON |
| `mcp.sock` | MCP JSON-RPC from the agent and the stdio adapter | newline JSON-RPC |
| `media.sock` | audio and view frames | length-prefixed binary |

## 13. `ui.candidates`

Deterministic enumeration of the closed list a model may choose from. No model
call, no free coordinates, at most 32 entries.

```jsonc
{"type":"request","id":"a1","request":
  {"method":"ui.candidates","task":"open youtube and play lofi","session":"agent","limit":32}}
```

| Param | Type | Default | Meaning |
|---|---|---|---|
| `task` | string | *required* | The user's task, used for text overlap only. |
| `session` | string | `"agent"` | The desktop session whose tree is read. |
| `limit` | number | 32 | Maximum candidates. Values above 32 are clamped, not rejected. |

```jsonc
{"type":"response","id":"a1","result":
 {"method":"ui.candidates","revision":42,"truncated":false,
  "candidates":[
    {"node_id":"0/3/7","role":"push_button","name":"Search",
     "actions":["click","focus"],"bounds":[10,20,80,24],"app":"firefox",
     "features":{"on_screen":true,"enabled":true,"visible":true,"text_overlap":0.8}}]}}
```

| Field | Meaning |
|---|---|
| `revision` | The snapshot the list was built from. **Required** on `ui.act`. |
| `truncated` | `true` when more than `limit` nodes qualified. |
| `node_id` | The only addressing a model may return. |
| `actions` | What the node offers, from `UiActionBackend::actions`. |
| `bounds` | In the session's `CoordSpace`; the model may read it, never submit it. |
| `features` | Deterministic scoring inputs, exposed for debugging. |

An empty list is a legitimate success: the selector/task matched nothing. A
missing session is `InvalidArgument`; an unreadable tree is `BackendUnavailable`.

## 14. `ui.act`

Executes one action against one resolved node. The request carries a node id, an
action name, and the revision the candidate list was built from — never a
coordinate.

```jsonc
{"type":"request","id":"a2","request":
  {"method":"ui.act","session":"agent","node_id":"0/3/7",
   "action":"click","args":{},"revision":42}}
```

| Param | Type | Required | Meaning |
|---|---|---|---|
| `session` | string | yes | The desktop session. |
| `node_id` | string | yes | From `ui.candidates`. |
| `action` | string | yes | Must be in that node's `actions`. |
| `args` | object | yes | Action-specific; `{}` for `click`. |
| `revision` | number | yes | Stale revision is refused. |

```jsonc
{"type":"response","id":"a2","result":
 {"method":"ui.act","revision":43,"method_used":"atspi","latency_ms":41}}
```

Evaluation order is fixed:

1. Reject a stale `revision` (`StaleRevision`) before touching the screen.
2. Re-resolve the node (`NodeGone` if it vanished).
3. Check the action is offered (`ActionNotOffered`).
4. Ask `fs-permission-gate`; a mutation prompts unless a session grant covers it.
5. Invoke natively. Only if no native action exists, compute the pointer target
   from the node's bounds and call `virtual-input`.
6. `invalidate()` the snapshot and return the new revision.

The audit entry is written **before** step 5, with the resolved target, action,
method, session, and request id. A crash mid-action still leaves a record of
intent. The response's `revision` is the post-invalidation value, not the
request's.

## 15. Consent v2

`ConsentRequest` grows generic fields. Filesystem tools keep `path` and
`operation` populated, so a v1 consent card still renders.

```jsonc
{"type":"consent_request","id":"req-42",
 "consent":{
   "session":"agent","server":"ui","tool":"ui.act",
   "target":"firefox › Search — button",
   "args_summary":"click {node_id: \"0/3/7\"}",
   "risk":"mutation",
   "provenance":"first_party",
   "path":null,"operation":null,
   "reason":"agent wants to click Search","tier":1,"fingerprint":null}}
```

| Field | Type | Meaning |
|---|---|---|
| `session` | string | Which session will act. |
| `server` | string | First-party id or sandboxed server id. |
| `tool` | string | Namespaced tool name. |
| `target` | string | App, window, and node name — the thing the user is approving. |
| `args_summary` | string | Human-readable arguments. For shell, the literal argv. |
| `risk` | `read` \| `mutation` \| `shell` \| `credential` \| `third_party` | Drives the card layout. |
| `provenance` | `first_party` \| `third_party` \| `remote` | Drives the untrusted badge. |
| `path` / `operation` | string \| null | Populated for filesystem tools only. |
| `fingerprint` | string \| null | Third-party server fingerprint. |
| `tier` | number | `1` = general consent, `2` = credential challenge. |

`ConsentResponse` is unchanged in shape:

```jsonc
{"type":"consent_response","id":"req-42",
 "response":{"approved":false,"scope_expansion":"once","credential":null}}
```

Scopes are `once`, `session`, and `persistent`. The gateway offers only the
scopes the policy allows: persistent is never offered for shell, filesystem
writes, or credentials. A denial is `ConsentDenied` with the same request id,
never an empty result.

## 16. Control and event messages

Broadcast to every connected client; none carries a request id. A client filters
by type.

| Type | Payload | When |
|---|---|---|
| `state_change` | `{state, reason?}` | Existing lifecycle state. |
| `session_state` | `{session, state, app?, since}` | A desktop session starts, acts, stops, fails. |
| `plan_update` | `{task_id, step, total?, title, status}` | The agent's plan advances. |
| `grounding` | `{task_id, node_id, name, confidence, model}` | A local decision, so a wrong click is visible first. |
| `tool_event` | `{task_id, server, tool, phase, ok?, error?}` | Tool call start/finish. |
| `transcript` | `{role, text, final}` | Prompt, answer, or a system line. |
| `model_status` | `{model, state, progress?, error?}` | not-installed / downloading / ready / failed. |
| `key_status` | `{present: bool, provider?}` | Presence only; the key is never sent. |
| `error` | `{code, message, retryable, detail?}` | A daemon-level failure. |
| `session_terminated` | `{reason}` | Kill or normal end. |

`plan_update` and `grounding` are display data. The UI must not derive consent
from them; consent is always `consent_request`.

## 17. Media channel

A separate Unix socket. Length-prefixed frames, drop-oldest backpressure.

```text
[u32 length][u8 kind][u8 codec][u16 reserved][payload]
```

`length` is the payload length in bytes, excluding the 8-byte header.

| Kind | Codec | Payload |
|---|---|---|
| `1` audio | `0` s16le | 16 kHz mono, 20 ms (640 bytes) |
| `2` video | `1` JPEG, `2` PNG | One frame, max 1280×720 |
| `3` control | `0` | Subscribe / unsubscribe / session id |

Rules:

- A subscriber sends a `3/0` frame naming the session and the kinds it wants.
- Audio is never dropped mid-utterance; video drops oldest first.
- Control and consent never travel here. A frame cannot approve anything.
- A closed socket unsubscribes; the producer stops encoding for that session.

## 18. MCP gateway

One endpoint for the agent and the stdio adapter:

| Property | Value |
|---|---|
| Endpoint | `$XDG_RUNTIME_DIR/automatron/mcp.sock` |
| Transport | newline-delimited JSON-RPC 2.0 |
| Auth | filesystem mode `0600` and directory `0700`; no token, no TCP |
| Tool name | `server.tool`, lowercase, one dot |
| `tools/list` | dynamic; assembled from the live registry |
| Deadline | per call, default 30 s (reads) / 120 s (shell); consent wait excluded |
| Cancellation | one token per call; a UI kill cancels all |
| Result cap | bytes and nodes, applied before the result reaches the agent |
| Third-party result | `untrusted: true`, plus `server` and `fingerprint` |

A server crash removes its tools from the next `tools/list` and emits
`tool_event`. A call to a removed tool is `ToolNotFound`, not `ServerUnavailable`.
A call to a server that is restarting is `ServerUnavailable`. The distinction is
the retry policy.

## 19. v2 error codes

Added to §6. A caller must treat an unknown code as non-retryable.

| Code | Retryable | Meaning |
|---|---|---|
| `StaleRevision` | ✅ | The candidate list was built from an older snapshot. Re-read and re-plan. |
| `NodeGone` | ✅ | The node no longer exists. |
| `ActionNotOffered` | ❌ | The node does not expose that action. |
| `ConsentRequired` | ✅ | A mutation needs a decision; the call is waiting. |
| `ConsentDenied` | ❌ | The user refused. Do not retry the same call. |
| `ServerUnavailable` | ✅ | An MCP server is down, starting, or quarantined. |
| `ToolNotFound` | ❌ | The tool is not in the live catalog. |
| `Cancelled` | ✅ | A kill or cancel aborted the call. |
| `CoordinateSpaceMismatch` | ❌ | The node and the session disagree about coordinates (R12.5). |
| `ModelUnverified` | ❌ | A model artefact failed its signature or hash check. |
| `SandboxStartFailed` | ❌ | A third-party server did not start inside the sandbox. |
| `AudioDeviceUnavailable` | ✅ | The microphone or sink is missing or in use. |
