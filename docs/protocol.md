# Harness IPC Protocol

The contract between the harness daemon (`automatron-harness`) and any client:
the Qt UI, the MCP server (`automatron-mcp`), or a debugging tool. The payload
types live in [`crates/harness-ipc`](../crates/harness-ipc/src/lib.rs); the
envelope lives in [`src/ipc/protocol.rs`](../src/ipc/protocol.rs). Change a type
and both ends must compile.

This document describes the **daemon** channel. The model-facing MCP surface
wraps the four UI-introspection operations and read-only session status; see §9.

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

Override the endpoint with `--pipe-name <path>` on the daemon. The MCP server
reads `AUTOMATRON_HARNESS_SOCKET`; it does not accept a CLI endpoint.

The daemon creates the socket. It removes a stale file at its own path at
startup, then binds. A client that finds a socket but gets `ECONNREFUSED` should
report it and retry; it must not unlink a socket it has not proved is dead.

The daemon is **multi-client**. The Qt UI and the MCP server may be connected at
the same time. A client disconnect ends only that client's task; the accept loop
stops on SIGINT or a listener failure.

---

## 2. Framing

**One JSON object per line** (newline-delimited JSON, UTF-8). There is no length
prefix. The desktop UI sends a role handshake on connection; request clients do not.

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

The desktop UI identifies itself once after connecting:

```jsonc
{"type":"client_hello","role":"desktop_ui"}
```

The daemon counts only connections with this role as UI attachments. MCP
request connections are not counted as attached desktop UIs.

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

### `get_session_status`

```jsonc
{"type":"request","id":"9","request":{"method":"get_session_status"}}
{"type":"response","id":"9","result":{"method":"get_session_status","running":true,"ui_attached":true,"scope":["/workspace"]}}
```

Read-only snapshot of session activity, desktop UI attachment, and configured
path scope. Stopping a session leaves the daemon available for a later resume.
This request does not start, stop, or supervise the daemon.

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

This protocol has no separate `protocol` field in the envelope. The change rules
are:

- Adding an **optional** request field or a method is a minor change.
- Removing or renaming a field, or changing a meaning, is a **major** change.
- `UiRequest` / `UiResponse` / `WireError` are the shared types. If they change,
  both the daemon and `automatron-mcp` must be rebuilt together — the compiler
  is the version check.

---

## 9. MCP mapping

`crates/mcp` exposes five read-only tools. It is a stateless client: each call
opens a connection, sends one request, waits for the matching `response` or
`response_error`, and disconnects.

| MCP tool | IPC request | Notes |
|---|---|---|
| `get_ui_tree` | `GetUiTree` | `root_id`, `include_collapsed` |
| `find_element` | `FindElement` | `query`, `limit` |
| `invalidate` | `Invalidate` | — |
| `doctor` | `Doctor` | — |
| `get_session_status` | `GetSessionStatus` | — |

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
| Action methods | The UI-introspection path is **read-only**. Clicks, keys, and pointer moves belong to `virtual-input`, behind the permission gate and the kill switch. |
| A caller-chosen walk budget | The daemon owns `TreeBudget`; a model cannot ask for an unbounded walk. |
