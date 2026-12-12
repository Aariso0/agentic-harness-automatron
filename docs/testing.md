# Testing the UI tools

How to prove the UI-introspection path works, cheapest layer first. Every
command here is meant to be copy-pasteable from the repo root.

For where each function lives, see `modules/ui-introspection/mcp.md` and
`modules/ui-introspection/ui-introspection.md`. This file is the operational procedure.

---

## 0. Layers

| Level | What it exercises | Needs a daemon? | Needs a model? |
|---|---|---|---|
| 0 | Rust unit + conformance tests | no | no |
| 1 | `Introspector` directly, fixture backend | no | no |
| 2 | daemon over its socket | yes | no |
| 3 | MCP server over stdio | yes | no |
| 4 | MCP server driven by an LLM | yes | yes |

Debug in that order. A failure at level 2 is not an MCP bug, and a failure at
level 4 is usually a model/prompt problem.

---

## 1. Level 0 — tests

```bash
cargo test -p ui-introspection          # facade + pipeline
cargo test -p automatron-mcp            # tool schemas, error mapping
cargo test -p harness-ipc               # wire round-trips
cargo test --test mcp_e2e               # real daemon + real rmcp client
cargo test --test release_automation    # release.toml, sync script, release wiring
cargo test --workspace --all-targets    # everything
```

`tests/mcp_e2e.rs` is the end-to-end proof: a real daemon on a Unix socket, the
real MCP server over an in-memory duplex, and a real `rmcp` client. It asserts
the tool list, a whole-tree read, a selector hit, a malformed-selector
`isError`, `invalidate`, `doctor`, and a reconnect.

`tests/release_automation.rs` checks that `release.toml` has a name and an
`x.y.z` version, that `scripts/sync-version.sh` stamps the root and crate
manifests, that the launcher resolves the `AppRun` symlink and seeds the data
directory, and that the release workflow stays triggered by `release.toml`,
names every artifact, and runs both CI workflows before releasing. The release
contract is in [`release.md`](release.md).

Conformance coverage lives in `crates/ui-introspection/tests/conformance/`;
`CONTEXT.md` there is the status map.

### Desktop UI

The palette is its own workspace with its own suite:

```bash
cd crates/desktop-ui
cargo test --locked --all-targets          # socket, endpoint, status, consent, brand
node --test web/render.test.mjs            # renderer model and key actions
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
sh scripts/check-tree.sh                   # no retired UI references or sources
```

That is 36 unit tests plus 2 client round-trip and 2 endpoint/spawn integration
tests, and 11 renderer tests. All five commands run together through
`sh scripts/test.sh`. The repository gate is:

```bash
cargo test --workspace --all-targets --locked && sh crates/desktop-ui/scripts/test.sh
```

The UI tests do not open a webview and do not need a daemon. They use a fake
Unix-socket peer for the round trip and pure functions for state, consent, and
the renderer. The contracts they prove are in [`ui.md`](ui.md).

Manual check on a real display:

```bash
cargo build --bin automatron-harness
(cd crates/desktop-ui && cargo run -- --no-spawn --socket /tmp/automatron-harness.sock)
```

Start a harness on that socket with `--ui-backend fixture`, then verify: the
palette opens with the red idle brand; a prompt turns it blue; Stop turns it
grey and refuses new prompts; Resume returns to the daemon state; a consent
request renders a card; Escape and focus loss hide the palette; the tray icon
tracks the same state. `crates/desktop-ui/scripts/capture.sh [output.png]`
builds, toggles, and screenshots the palette for a visual diff.

---

## 2. Level 1 — call the facade directly

No daemon, no socket, no display. Add a test to
`crates/ui-introspection/tests/`:

```rust
use backend_fixture::demo_tree;
use ui_introspection::{ExtractOptions, Introspector};

#[test]
fn standalone_facade_smoke() {
    let ui = Introspector::new(demo_tree(), "fixture");

    let tree = ui.get_ui_tree(&ExtractOptions::default()).expect("walk");
    assert!(tree.nodes.iter().any(|n| n.name.as_deref() == Some("Save")));

    let found = ui
        .find_element("button[name='Save']", 50, false, Default::default())
        .expect("selector");
    assert_eq!(found.matched.len(), 1);

    let report = ui.doctor();
    assert!(report.ok && !report.checks.is_empty());

    assert!(ui.invalidate() > tree.revision);
}
```

The fixture contains a hidden `report.txt` and an offscreen node that are pruned
on purpose, so a passing walk proves pruning is not a no-op.

---

## 3. Level 2 — the daemon over its socket

```bash
cargo build --bin automatron-harness
./target/debug/automatron-harness \
  --pipe-name /tmp/automatron-harness.sock \
  --ui-backend fixture
```

`--ui-backend none` disables the service with `BackendUnavailable`; use it to
test the failure path. The daemon stays up when clients disconnect and stops on
`SIGINT`. It writes `audit/audit.log` relative to its working directory.

Minimal client, including the rule that matters:

```python
import json, socket

def call(rid, request):
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.connect("/tmp/automatron-harness.sock")
    s.sendall((json.dumps({"type": "request", "id": rid, "request": request}) + "\n").encode())

    buf = b""
    while True:
        while b"\n" not in buf:
            buf += s.recv(65536)
        line, _, buf = buf.partition(b"\n")
        message = json.loads(line)
        if message.get("id") != rid:   # broadcast, not our answer
            continue
        s.close()
        return message

print(call("1", {"method": "doctor"}))
print(call("2", {"method": "get_ui_tree"})["result"]["tree"]["revision"])
print(call("3", {"method": "find_element", "query": "button[name='Save']"}))
```

The daemon sends `{"type":"state_change","state":"Idle"}` to every client on
connect. Do not assume the first line is the answer; skip messages without your
`id`. `docs/protocol.md` §3 and §10 state the same rule.

The wire shapes are in `docs/schema.md`; tree nodes are flat and use one-letter
keys (`i` id, `r` role, `n` name, `b` bounds, `k` children, `s` state, `v`
visible, `u` untrusted).

### The aggregated gateway (same daemon, second socket)

The daemon also serves every enabled first-party MCP server as one endpoint:

```bash
./target/debug/automatron-harness \
  --pipe-name /tmp/automatron-harness.sock \
  --mcp-socket /tmp/automatron-mcp.sock \
  --ui-backend fixture
# [Harness] MCP gateway on '/tmp/automatron-mcp.sock' with servers: ui
```

The default path is `$XDG_RUNTIME_DIR/automatron/mcp.sock`; `--mcp-socket`
overrides it. The socket is mode `0600` and its directory `0700` — filesystem
permissions are the only authentication. Every tool is named `server.tool`
(today: `ui.doctor`, `ui.find_element`, `ui.get_ui_tree`, `ui.invalidate`).

```bash
python3 - <<'PY'
import json, socket
s = socket.socket(socket.AF_UNIX); s.connect("/tmp/automatron-mcp.sock")
f = s.makefile("rwb")
def rpc(i, method, params=None):
    f.write((json.dumps({"jsonrpc": "2.0", "id": i, "method": method,
                         "params": params or {}}) + "\n").encode()); f.flush()
    return json.loads(f.readline())
rpc(1, "initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                      "clientInfo": {"name": "probe", "version": "0"}})
f.write(b'{"jsonrpc":"2.0","method":"notifications/initialized"}\n'); f.flush()
print([t["name"] for t in rpc(2, "tools/list")["result"]["tools"]])
print(rpc(3, "tools/call", {"name": "ui.get_ui_tree", "arguments": {}})["result"]["isError"])
print(rpc(4, "tools/call", {"name": "ui.nope", "arguments": {}})["result"]["structuredContent"])
PY
```

Expect `False`, then `{"code": "ToolNotFound", ...}`. Two rules are worth
knowing when a result surprises you:

- A call is gated *before* dispatch. The daemon mounts the host with an
  allowlist of the four `ui.*` read tools, so a tool that is declared but not
  allowlisted returns `ConsentDenied`, not an empty result.
- A second daemon on a live socket fails with `AddrInUse`; a socket left by a
  crashed daemon is detected as dead and replaced. `SIGINT` removes both
  sockets.

---

## 4. Level 3 — the MCP server by hand

```bash
cargo build -p automatron-mcp
export AUTOMATRON_HARNESS_SOCKET=/tmp/automatron-harness.sock
./target/debug/automatron-mcp      # JSON-RPC on stdout, logs on stderr
```

The server does not spawn the daemon. Drive it with any MCP client, or by hand:
send `initialize`, then `notifications/initialized`, then `tools/list` and
`tools/call`. Today the expected tool set is exactly
`doctor`, `find_element`, `get_ui_tree`, `invalidate`. After the v2 gateway
lands, the adapter forwards every enabled `server.tool` (including
`ui.candidates` and `ui.act`), and the four bare names remain as one-release
aliases.

A failure is `isError: true` **and** a `{code, message, retryable}` body — never
an empty success. `stdout` carries JSON-RPC only; a stray `println!` corrupts
the stream.

---

## 5. Level 4 — connect a model

### opencode (local MCP server)

```json
{
  "$schema": "https://opencode.ai/config.json",
  "mcp": {
    "automatron": {
      "type": "local",
      "command": ["/abs/path/to/target/debug/automatron-mcp"],
      "environment": { "AUTOMATRON_HARNESS_SOCKET": "/tmp/automatron-harness.sock" },
      "enabled": true
    }
  }
}
```

Tools appear prefixed with the server name (`automatron_find_element`, …).

### Claude Desktop / Claude Code

```json
{
  "mcpServers": {
    "automatron": {
      "command": "/abs/path/to/target/debug/automatron-mcp",
      "env": { "AUTOMATRON_HARNESS_SOCKET": "/tmp/automatron-harness.sock" }
    }
  }
}
```

```bash
claude mcp add --transport stdio automatron \
  --env AUTOMATRON_HARNESS_SOCKET=/tmp/automatron-harness.sock \
  -- /abs/path/to/target/debug/automatron-mcp
```

### Ollama

Ollama does not speak MCP, so the client has to forward tool schemas to
`POST /api/chat` and send `tool` messages back. The model must list `tools` in
`ollama show <model>`.

```python
import json, subprocess, urllib.request

proc = subprocess.Popen(["./target/debug/automatron-mcp"], stdin=subprocess.PIPE,
                        stdout=subprocess.PIPE, text=True, bufsize=1)
state = {"id": 0}

def rpc(method, params=None):
    state["id"] += 1
    proc.stdin.write(json.dumps({"jsonrpc": "2.0", "id": state["id"],
                                 "method": method, "params": params or {}}) + "\n")
    proc.stdin.flush()
    while True:
        message = json.loads(proc.stdout.readline())
        if message.get("id") == state["id"]:
            return message["result"]

rpc("initialize", {"protocolVersion": "2024-11-05", "capabilities": {},
                   "clientInfo": {"name": "ollama-loop", "version": "0"}})
proc.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n')
proc.stdin.flush()

tools = [{"type": "function", "function": {
    "name": tool["name"], "description": tool.get("description", ""),
    "parameters": tool["inputSchema"]}} for tool in rpc("tools/list")["tools"]]

messages = [{"role": "user", "content": "Find the Save button."}]
for _ in range(8):
    request = urllib.request.Request(
        "http://localhost:11434/api/chat",
        json.dumps({"model": "qwen2.5:7b", "messages": messages,
                    "tools": tools, "stream": False}).encode(),
        {"Content-Type": "application/json"})
    message = json.load(urllib.request.urlopen(request))["message"]
    messages.append(message)
    if not message.get("tool_calls"):
        print(message["content"])
        break
    for call in message["tool_calls"]:
        name = call["function"]["name"]
        result = rpc("tools/call", {"name": name,
                                    "arguments": call["function"]["arguments"]})
        messages.append({"role": "tool", "tool_name": name,
                         "content": json.dumps(result.get("structuredContent", {}))})
```

### OpenAI-compatible APIs

Same loop with three differences: `POST {base}/chat/completions` with a bearer
token; tool arguments arrive as a JSON string; tool messages carry
`tool_call_id`.

---

## 6. Failure map

| Symptom | Cause | Fix |
|---|---|---|
| Palette says `Harness offline` | no live socket, spawn disabled, or the sibling harness is missing | start the harness, install it next to `automatron-ui`, or drop `--no-spawn` |
| Tray icon missing | no StatusNotifier/AppIndicator host | start a tray host; use `--toggle` to summon |
| `Alt+Space` does nothing | Wayland session | use the tray or `automatron-ui --toggle` |
| Renderer test fails on an unknown key | `render.js` key map changed | update `keyAction` and its test together |
| `check-tree.sh` reports a retired reference | a doc or build file still names the old UI | update the live doc; historical records are excluded |
| `BackendUnavailable` | daemon not running / wrong socket | start it; set `AUTOMATRON_HARNESS_SOCKET` |
| `BackendUnavailable` naming `--ui-backend` | daemon started with `none` | restart with `fixture` |
| `Timeout` | wedged daemon or backend | check the daemon; run `doctor` |
| `InvalidQuery` | selector syntax error | check quoting; read `span`/`near` |
| `InvalidArgument` for `root_id` | stale or malformed id | re-read the tree |
| stale tree after an action | cache hit | `invalidate`, then re-read |
| MCP handshake garbage | a `println!` on stdout | log to stderr only |
| model never calls a tool | model lacks tool support | use a tool-capable model |

`doctor.ok` means the diagnostic ran, not that every check passed. Read
`checks[].ok`.

---

## 7. What is out of scope

No action tools on the daemon's read-only `UiRequest` channel. Mutations are
gateway tools (`ui.act`) routed through `ui-action` and the gate. No daemon
spawning from the adapter, no model-chosen walk budget. See
`modules/ui-introspection/mcp.md` and `docs/decisions/` D1.
