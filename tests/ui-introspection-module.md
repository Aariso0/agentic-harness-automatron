# UI Introspection Module — Detailed Explanation

## What this is

The UI Introspection module is the "eyes" of the Automatron harness. It turns the host OS's accessibility tree into a structured, read-only snapshot of what's on screen (applications, windows, tabs, buttons, text fields, etc.) with roles, names, bounds, and state. That snapshot lets an AI model reason about the UI and coordinate with `virtual-input` (mouse/keyboard) to act on it.

This repo is a Cargo workspace. The pieces involved:
- `crates/ui-introspection/` — the facade (`Introspector`) and pipeline
- `crates/backend-trait/`, `crates/backend-fixture/`, `crates/backend-linux/` — OS/backends (fixture is deterministic for tests; Linux AT-SPI is a prototype)
- `crates/harness-ipc/` — shared wire types (`UiRequest`/`UiResponse`/`WireError`)
- `src/ipc/` — daemon service (`UiService`) + multi-client transport
- `src/main.rs` — `automatron-harness` daemon binary
- `crates/mcp/` — `automatron-mcp` stdio MCP server
- `docs/api/schema.md`, `docs/api/protocol.md` — wire/schema contracts

## Why we built it this way

The model needs to answer: "Where is the Play button in the YouTube tab of Chrome?" and click it. To do that safely and cheaply:
1. **Don't make the model track node IDs** — it describes what it wants with selectors. The backend resolves to nodes and returns coordinates.
2. **Keep context small** — don't dump the entire desktop on every turn. Use targeted lookups.
3. **Return actionable coordinates** — every node has bounds in a declared coordinate space so the model can compute a click point.
4. **Stay read-only** — the introspection path has no action verbs. Clicking/typing lives in `virtual-input` behind permissions.

## The wire shape (flat + `k` child ids)

`get_ui_tree` returns a flat array of nodes, not a deeply nested JSON object tree. Each node references children by id:

```json
{
  "revision": 3,
  "root": "0@...",
  "coord": {"o": "top_left", "s": 1.0, "d": [0,0,1024,768], "b": [0,0,1024,768]},
  "nodes": [
    {"i": "0@...", "r": "application", "n": "Google Chrome", "k": ["0.1@..."], "b": [0,0,800,600], "s": {...}, "v": true, "u": true},
    {"i": "0.1@...", "r": "window", "n": "YouTube - ...", "k": ["0.1.0@..."], ...},
    {"i": "0.1.0@...", "r": "tab", "n": "YouTube", "k": ["0.1.0.0@..."], ...},
    {"i": "0.1.0.0@...", "r": "button", "n": "Play", "k": [], "b": [450.0, 320.0, 40.0, 40.0], "s": {"e": true, ...}, "v": true, "u": true}
  ],
  "report": {"visited": 10, "emitted": 8, "pruned": 2, ...}
}
```

**Why flat + `k` is efficient:**
- **One copy per node** — no duplication of subtrees.
- **O(1) lookup by id** — easy to follow ancestors/children, diff revisions, and deduplicate.
- **Easy to slice** — return only matches + ancestors (`find_element`) or re-root a subtree (`get_ui_tree` with `root_id`).
- **Cheaper tokens** — less nesting overhead; you can omit irrelevant nodes entirely.
- **Cache-friendly** — the daemon caches the default whole-tree snapshot; scoping doesn't poison it.

The tradeoff: you traverse by ids (`k`), not by drilling into nested objects. For an LLM using selectors it's fine — it describes what it wants, not the id path.

## Coordinates

Each node has `b: [x, y, w, h]` (floats) in the declared `CoordSpace` (`coord` on the tree/result). To click the center:
```python
x,y,w,h = node["b"]
cx, cy = x + w/2, y + h/2
```
Check `v` (visible) and `s.e` (enabled). Pass `(cx, cy)` to `virtual-input`'s `move` + `click`. Never assume pixel alignment without respecting the coordinate space.

## Finding elements (the right way)

There are two operations:

### `get_ui_tree` (expensive, use sparingly)
Returns the whole desktop or a re-rooted subtree when `root_id` is provided. Use it to discover structure (which app/window is which) and grab ids for scoping.

### `find_element` (preferred, cheap in context)
Takes a CSS-like selector, returns **matches + their ancestor chain** in the flat list, plus coordinates and revision. You can scope it with `root_id` to only search inside a specific app/window/tab.

**Selector examples (see `docs/api/protocol.md` §5):**
- `button` — all buttons
- `button[name='Save']` — exact name
- `button[name*='Play']` — contains
- `tab[name*='YouTube']` — tabs matching
- `window[name*='Visual Studio Code'] tab` — descendant
- `window > button` — direct child

**Flow to click "Play" in YouTube tab of Chrome:**
1. `get_ui_tree()` → find Chrome window, note its id (e.g. `0.1@...`)
2. `find_element(query="tab[name*='YouTube']", root_id="0.1@...")` → find the tab, can also scope further
3. `find_element(query="button[name*='Play']", root_id="<tab_or_window_id>")` → get the Play button node with `b`, check visible/enabled
4. Compute center and call `virtual-input` `move(x,y)` then `click(button=1)`
5. Optionally `invalidate()` after actions that change the screen

## Architecture

```
LLM / MCP Client
        │  JSON-RPC (stdio)
        ▼
automatron-mcp (crates/mcp) — stateless translator, no cache/backend
        │  newline-delimited JSON over Unix socket
        ▼
automatron-harness (src/main.rs) — daemon, multi-client, owns cache/revision/audit
        │  in-process
        ▼
UiService (src/ipc/ui.rs) → Introspector (crates/ui-introspection)
        │
        ▼
UiBackend (backend-trait) → backend-fixture / backend-linux
```

Key points:
- Daemon owns the single cache, revision counter, backend, and audit trail. MCP connects per call and doesn't spawn the daemon.
- Broadcasts (`state_change`) go to all clients — clients must skip messages without their request id.
- Every permission decision is logged to `audit/audit.log`. MCP tool calls here are read-only.
- `stdout` is JSON-RPC only; all logs go to `stderr`.

## How to run it

### 1) Build
```bash
cd "/mnt/shareddata/projects/agentic harness"
cargo build --bin automatron-harness
cargo build -p automatron-mcp
# or: cargo build --bins
```

### 2) Start daemon
```bash
./target/debug/automatron-harness --pipe-name /tmp/automatron-harness.sock --ui-backend fixture
```
With `fixture` you'll see the demo tree. With a real backend (when implemented) you'd see actual apps like VSCode/Chrome. Keep this terminal open.

### 3) Find elements (raw socket)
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
        m = json.loads(line)
        if m.get("id") != rid:
            continue
        s.close()
        return m

# Find all tabs (desktop-wide)
tabs = call("1", {"method": "find_element", "query": "tab"})["result"]["result"]
for mid in tabs["matched"]:
    n = next(x for x in tabs["nodes"] if x["i"]==mid)
    print(n["i"], n["r"], n["n"], n["b"])

# Scope to a window for fewer results / faster
# win = call("2", {"method": "find_element", "query": "window[name*='Code']", "limit": 5})["result"]["result"]
# win_id = win["matched"][0]
# tabs = call("3", {"method": "find_element", "query": "tab", "root_id": win_id})["result"]["result"]
```

### 4) Use via MCP
```bash
export AUTOMATRON_HARNESS_SOCKET=/tmp/automatron-harness.sock
./target/debug/automatron-mcp
```
The MCP server exposes `get_ui_tree`, `find_element` (with optional `root_id`), `invalidate`, `doctor`. Any MCP-capable client (antigravity, Claude) can use them.

> Note : the mcp capable client will also be build by the team but for testing of this module other mcp capable clients like claude and antigravity can be used

## Changes made for this workflow
- Added `root_id` scoping to `find_element` across the entire stack (harness-ipc → daemon → ui-introspection facade + `find_element_scoped` → MCP). This lets the model narrow searches to an app/window/tab without scanning everything.
- Grouped UI-related module cards under `modules/ui-introspection/` with `CONTEXT.md` files.
- Updated protocol/docs and module cards to document scoping + the selector-based flow.

## Tests
```bash
cargo test -p harness-ipc -p automatron-mcp -p ui-introspection
cargo test --test mcp_e2e
cargo test --workspace --all-targets
```
