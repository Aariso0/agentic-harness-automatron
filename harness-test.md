# Test the harness by hand

Three pieces, one machine: the Rust daemon, the Qt UI, and the AT-SPI tree dump.
No model needed. About 10 minutes from a clean checkout, 2 minutes if you have
built before.

---

## 1. Start the daemon

```bash
cd "/mnt/shareddata/projects/agentic harness"
cargo build --locked
./target/debug/automatron-harness
```

Leave it running. Expect:

```
[Harness] MCP gateway on '/run/user/1000/automatron/mcp.sock' with servers: ui
[Harness IPC] Listening. The daemon stays up when clients disconnect.
```

Two sockets now exist:

| Socket | Who talks to it |
|---|---|
| `/tmp/automatron-harness.sock` | the Qt UI |
| `$XDG_RUNTIME_DIR/automatron/mcp.sock` | any MCP client |

## 2. Start the UI

Run from the repo root (the subshell keeps your working directory):

```bash
(cd ui && mkdir -p build && cd build \
  && cmake -DCMAKE_BUILD_TYPE=Release .. \
  && cmake --build . -j$(nproc))
QT_ACCESSIBILITY=1 QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1 ui/build/bin/Voice-AI
```

First build is about a minute. `QT_ACCESSIBILITY=1` is what makes the app show
up in the accessibility tree; without it the tree dump will not list it.

Pass: `pgrep -x Voice-AI` prints a pid, and the daemon log gains no error line.

## 3. Dump the real tree

```bash
cargo build -p backend-linux --bin atspi-tree
./target/debug/atspi-tree -o /tmp/atspi.json
python3 -c "
import json
for a in json.load(open('/tmp/atspi.json')):
    print(a['tree']['name'], '|', a['tree']['role'], '|', a['tree']['child_count'])
"
```

Pass: `Voice-AI` appears, plus whatever else is open. Real windows are not
empty:

```
Thunar  | application | 4
Voice-AI | application | 1
```

Our own app exposes a custom-painted orb, so its subtree is shallow
(`application -> filler`). That is expected, not a failure — walk `Thunar` to see
a populated tree.

**If it says "AT-SPI accessibility is disabled":**

```bash
gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
  --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled "<true>"
```

Then **restart the UI**. The bridge decides at startup whether to register.

## 4. Call the gateway

```bash
python3 - "$XDG_RUNTIME_DIR/automatron/mcp.sock" <<'PY'
import json, socket, sys
s = socket.socket(socket.AF_UNIX); s.connect(sys.argv[1])
f = s.makefile("rwb")
def rpc(i, m, p=None):
    f.write((json.dumps({"jsonrpc":"2.0","id":i,"method":m,"params":p or {}})+"\n").encode()); f.flush()
    return json.loads(f.readline())
rpc(1, "initialize", {"protocolVersion":"2025-06-18","capabilities":{},
                      "clientInfo":{"name":"harness-test","version":"0"}})
f.write(b'{"jsonrpc":"2.0","method":"notifications/initialized"}\n'); f.flush()
print([t["name"] for t in rpc(2,"tools/list")["result"]["tools"]])
r = rpc(3,"tools/call",{"name":"ui.get_ui_tree","arguments":{}})["result"]
print("isError:", r["isError"], "nodes:", len(r["structuredContent"]["nodes"]))
print(rpc(4,"tools/call",{"name":"ui.nope","arguments":{}})["result"]["structuredContent"]["code"])
PY
```

Pass:

```
['ui.doctor', 'ui.find_element', 'ui.get_ui_tree', 'ui.invalidate']
isError: False nodes: 8
ToolNotFound
```

The `8` is the **fixture** tree. The daemon still serves `--ui-backend fixture`;
it does not yet read AT-SPI. The live desktop tree is step 3. That gap is the
next piece of work, not a test failure.

## 5. Stop everything

```bash
pkill -x Voice-AI
pgrep -x automatron-harn | xargs -r kill -INT   # comm is truncated to 15 chars
```

`-x` matters: a loose `pkill -f` matches your own shell command and kills it.

---

## Cheat sheet

| Symptom | Cause | Fix |
|---|---|---|
| `AddrInUse` on start | another daemon owns the gateway | `pgrep -x automatron-harn \| xargs -r kill -INT` |
| tree dump lists no apps | a11y status false, or app launched without `QT_ACCESSIBILITY=1` | set status (step 3), relaunch UI |
| `ToolNotFound` for a real tool | tool not in the allowlist | `src/main.rs`, `AllowListPolicy::new([...])` |
| UI exits instantly, empty log | no `WAYLAND_DISPLAY` / `DISPLAY` | run it inside the graphical session |
| gateway socket missing | daemon started with `--ui-backend none` | drop the flag |
