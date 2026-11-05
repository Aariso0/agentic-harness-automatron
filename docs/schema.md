# Wire Schema — `UITreeNode`

The serialization contract. **This file is intended to be generated from the
source types** (`crates/ui-introspection/src/tree/node.rs` and its `serde`
attributes) so it cannot drift.

> **Current status: hand-maintained, not yet generated.** The `gen-schema`
> binary this header describes **does not exist yet** (deferred; the
> `encoder` module card records the plan). Until it does, this file is
> the human-readable spec and the R14 conformance test
> (`crates/ui-introspection/tests/conformance/r14_serialization.rs`) is what
> catches drift from the source. When `gen-schema` lands, hand-edits here will be
> overwritten — which is the intended outcome.

Everything here is **minified JSON**: no whitespace, short keys. This payload
lands in a caller's context window, so every byte is a direct token cost.

---

## 1. Coordinate spaces

```rust
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub struct CoordSpace {
    pub origin:  Origin,      // TopLeft | PhysicalPx
    pub scale:   f64,         // logical -> physical multiplier
    pub display: DisplayRect, // which display this snapshot describes
    pub bounds:  Rect,        // full desktop, in `origin` space
}
```

| Field | Wire | Type | Notes |
|---|---|---|---|
| `origin` | `o` | `"top_left"` \| `"physical_px"` | Never assume. macOS is top-left; Quartz is bottom-left, and that trap is real. |
| `scale` | `s` | number | Logical → physical multiplier. **Varies per display on Windows.** |
| `display` | `d` | `[x, y, w, h]` | The one display this snapshot describes. |
| `bounds` | `b` | `[x, y, w, h]` | Full desktop, in `origin` space. |

`CoordSpace` is a **required** field on every `UITreeNode`. A caller must never
have to guess which space a bounding box is in.

> A coordinate space mismatch between a snapshot and an action is a **hard
> error** on the caller's side. Never a silent conversion.

---

## 2. Rectangles

```jsonc
[x, y, width, height]     // 4 numbers, never null when present
```

Bounds are `f64` in the source (`tree/coords.rs`), so `serde_json` emits them with
a trailing `.0` when whole: `[0.0, 0.0, 2560.0, 1440.0]`, **not** `[0, 0, 2560, 1440]`.
A consumer must parse these as floats, not integers.

`null` means **the OS did not report bounds** — a genuinely different fact from
`[0.0, 0.0, 0.0, 0.0]`, which means degenerate bounds and marks the node
non-actionable. Both cases prune the node; they are still distinct values.

---

## 3. `Role`

A closed vocabulary. **Every platform maps into it**, which is what makes the
caller's job OS-independent.

```jsonc
"button" | "link" | "text_field" | "checkbox" | "radio_button" | "combo_box"
| "list_item" | "menu_item" | "tab" | "slider" | "spin_button" | "switch"
| "tree_item" | "cell" | "row" | "window" | "dialog" | "menu" | "toolbar"
| "list" | "tree" | "table" | "scroll_bar" | "progress_bar" | "image"
| "static_text" | "heading" | "separator" | "group" | "pane" | "application"
| "document" | "scroll_view" | "indicator" | "generic"
```

`"generic"` is a **valid, expected** value. It means "the OS role was not
recognized and we mapped it to the closest neutral role" — and it is never a
reason to drop the node. A node that is present-but-generic is strictly more
useful than a node that is missing, because the caller can tell the difference
between "not there" and "not reported."

---

## 4. `NodeState`

```jsonc
"state": {
  "e":  true,     // enabled   — null | bool
  "f":  false,    // focused   — null | bool
  "c":  null,     // checked   — null | bool   (tri-state: checkbox, radio, switch)
  "sel": null,    // selected  — null | bool
  "exp": true     // expanded  — null | bool   (tri-state: disclosure, tree, combo)
}
```

**Every field is `null` or boolean. There is no default.** `null` means the OS did
not report it. `false` means the OS reported false. Conflating them is how a
caller ends up acting on a disabled element.

All five keys are always present. Absent-key-means-default is not a rule here.

> This is deliberate and load-bearing. The encoder module blueprint once proposed
> "selective state emission" (omit fields equal to a role default) — that idea is
> **superseded**, because it would reintroduce exactly the `null` vs `false`
> conflation this section forbids.

---

## 5. `WireNode`

```rust
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct WireNode {
    pub i: NodeId,            // "i"
    pub r: Role,              // "r"
    pub n: Option<String>,    // "n"   accessible name
    pub b: Option<[f64; 4]>,  // "b"   bounds [x, y, w, h]
    pub s: NodeState,         // "s"
    pub k: Vec<NodeId>,       // "k"   child ids
    pub v: bool,              // "v"   visible
    pub u: bool,              // "u"   content is untrusted
}
```

| Key | Type | Always present | Meaning |
|---|---|---|---|
| `i` | string | ✅ | `NodeId`. Stable within a snapshot; see below. |
| `r` | string | ✅ | Normalized role. |
| `n` | string \| null | ✅ | Accessible name. `null` ≠ `""`. |
| `b` | array \| null | ✅ | Bounds, canonical space. `null` when unreported. |
| `s` | object | ✅ | State. See above. |
| `k` | array | ✅ | Child `NodeId`s. May be empty. |
| `v` | bool | ✅ | Visible in the current screen state. |
| `u` | bool | ✅ | **Untrusted.** See [§7](#7-untrusted-content-marking). |

### Example

```jsonc
{"i":"0.3.1@9f3c1a7b2e8d4f60","r":"button","n":"Save","b":[100.0,200.0,80.0,24.0],
 "s":{"e":true,"f":false,"c":null,"sel":null,"exp":null},
 "k":[],"v":true,"u":true}
```

Note the `NodeId` carries a 16-hex content hash (see §6), and bounds are floats
(see §2).

### The shape is a flat array, not nested subtrees

```jsonc
{
  "nodes": [
    { "i": "0@a1b2c3d4e5f60718",     "k": ["0.1@...", "0.2@..."] },  // a window
    { "i": "0.1@...",               "k": ["0.1.0@..."] },            // a toolbar
    { "i": "0.1.0@...",             "k": [] }                        // a button
  ]
}
```

(Child ids are shown elided as `0.1@...`; on the wire each carries its own full
content hash.)

Children are referenced by id, not inlined. Two reasons, both load-bearing:

1. **Size.** A pruned parent does not re-serialize its children, and no subtree
   is ever duplicated.
2. **Diffability.** Diffing two snapshots becomes a set operation over ids
   instead of a tree comparison. See `docs/decisions.md`.

---

## 6. `NodeId`

```jsonc
"i": "0.3.1.7"                          // structural path only
"i": "0.3.1.7@f9a2c1b304d5e6f7"         // with a content hash (the normal case)
```

- **Structural path** — child indices from the root. Cheap, survives re-walks of
  an unchanged tree.
- **Content hash** — over `(role, name, bounds, state)`. Distinguishes siblings
  at the same index after a shift, so `0.3.1.7` holding a *different* button is
  reported as changed rather than silently unchanged.

**Format.** The hash is the full `u64` from `std`'s `DefaultHasher`, rendered as
exactly **16 lowercase hex digits** (`{:016x}`). Parsing accepts a short hex
string and zero-extends it, but the encoder always *emits* 16 digits.

**The hash is attached on every node, not conditionally.** Both
`Addresser::assign_id` and `Addresser::assign_ids_to_tree` call
`NodeId::with_hash`, so in practice every id in a real payload carries a hash.
The hash-less form (`path_only`) is a valid, parseable value — used by tests and
by callers that only need a path — but it is not what the encoder produces. The
phrase "when disambiguation applies" describes intent, not current behaviour:
today, disambiguation always applies.

> **Size consequence.** The 16-hex suffix is ~17 bytes of every id, and each id
> is paid *twice* per edge (once as a node's `i`, once inside its parent's `k`).
> This is the dominant per-node cost — measured at ~200 bytes/node. See §10.

### Stability contract

| Guarantee | Scope |
|---|---|
| Unique within a snapshot | Always |
| Stable across walks of an **unchanged** tree | Yes |
| Unaffected by **pruning** | Yes — ids are assigned before pruning |
| Sufficient to scope `get_ui_tree(root_id)` | Yes |
| Stable across **tree mutations** | **No.** Inserting a node shifts every path below it. |

That last row is a documented limitation, not a defect to discover in
production. Ids are sound for the post-action checkpoint case — seconds apart,
one element, small mutation. They are **not** sound for long-lived references,
and nothing should treat them as such.

---

## 7. Untrusted content marking

The `u` flag marks a node whose text-bearing fields contain content that
originated **outside** the machine's own trusted UI chrome.

| `u` | Meaning |
|---|---|
| `false` | Structural chrome — the application's own frame, window title bar, standard control labels. |
| `true` | Third-party text: web page content, document bodies, email bodies, other applications' labels, clipboard-adjacent text. |

**On-screen text is attacker-controlled.** It reaches a caller's context as if it
were structure. The `u` flag is what lets the receiving system tell the
difference.

**Mark, never sanitize.** Escaping or filtering a name field mangles legitimate
UI and breaks the caller for no safety gain. The marking is the correct layer.

> The exact marking scheme is **open question 5** and it affects whatever consumes
> this crate — it is not settled here. `u` is a proposal. If a consumer disagrees,
> change it deliberately and record the change in `docs/decisions.md`.

---

## 8. `WalkReport`

Truncation must be **visible**. Always present, never omitted when true.

```jsonc
"report": {
  "visited": 4213,          // nodes examined
  "emitted": 1187,          // nodes in `nodes` after pruning
  "pruned":  3026,          // removed by pruning rules
  "skipped": 0,             // unreadable nodes, counted not dropped
  "collapsed": 1,           // containers whose children were not walked
  "truncated": false,       // did the walk hit a budget?
  "cutoff": null,           // null | "max_nodes" | "max_depth" | "deadline" | "off_screen"
  "elapsed_ms": 214
}
```

| Key | Type | Meaning |
|---|---|---|
| `visited` | number | Nodes examined, including pruned, skipped, and failed. |
| `emitted` | number | Nodes present in `nodes`. |
| `pruned` | number | Removed by pruning rules. Reported, never silent. |
| `skipped` | number | Nodes a backend call failed to read. Counted, never silently dropped (R5.2). |
| `collapsed` | number | Collapsed containers whose children were deliberately not walked (R8.2). |
| `truncated` | bool | Did a budget cut the walk short? |
| `cutoff` | string \| null | **Non-null whenever `truncated` is true.** |
| `elapsed_ms` | number | Wall clock for the walk. |

`skipped` and `collapsed` are always emitted. They accept an absent value on
input (older payloads decode) but are never omitted on output.

> A silently-truncated tree reads as "there is nothing there." A caller that
> believes the screen is empty will either do nothing or do something
> unpredictable. This is the single worst failure a perception system can have,
> and it is entirely avoidable: set the flag.

---

## 9. `UITreeNode` — the top level

```rust
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct UITreeNode {
    pub revision: u64,                  // monotonic; bumps on each rebuild
    pub root:     NodeId,               // the root node's id
    pub coord:    CoordSpace,           // REQUIRED — which space `b` is in
    pub nodes:    Vec<WireNode>,        // flat, id-addressed
    pub report:   WalkReport,           // truncation visible here
}
```

```jsonc
{
  "revision": 42,
  "root": "0@f1d6987d73c45baf",
  "coord": {"o":"physical_px","s":1.0,"d":[0.0,0.0,2560.0,1440.0],"b":[0.0,0.0,2560.0,1440.0]},
  "nodes": [ /* … */ ],
  "report": {"visited":4213,"emitted":1187,"pruned":3026,"skipped":0,
             "collapsed":1,"truncated":false,"cutoff":null,"elapsed_ms":214}
}
```

`root` is a `NodeId`, so like every other id it carries its content hash (§6).
`scale`, `display`, and `bounds` are `f64` and serialize with a trailing `.0` (§2).

Every field is required on output. `skipped` and `collapsed` accept an absent
value on input so payloads written before those diagnostics existed still
decode; every other field is required in both directions.

---

## 10. Size budget

| Quantity | Target |
|---|---|
| Pruned tree, typical desktop | **< 100 KB** |
| `find_element` result, 1–20 matches | **< 4 KB** |
| Unpruned raw tree | not shipped, ever |

**Measured (encoder, 2026-10-20).** A flat node with a name, bounds, state, and a
hashed id costs **~200 bytes** on the wire. The dominant term is the 16-hex
content hash on every `NodeId` (§6), paid twice per edge. At that rate the
100 KB ceiling lands at roughly **500 nodes**:

| Nodes | Serialized |
|---|---|
| 200 | ~40 KB |
| 300 | ~60 KB |
| **500** | **~99 KB** |
| 1000 | ~199 KB |

So the ceiling holds for a realistic **pruned** desktop (~500 actionable nodes)
and is exceeded by a 1000-node tree. That is expected: a 1000-node *pruned* tree
means pruning is not aggressive enough. It is a pruning bug, not a budget
problem — raise the budget only with a measurement attached, and record it in
`docs/decisions.md`. The R14.3 conformance test uses a 500-node fixture as the
"typical desktop" and asserts the ceiling against it.

---

## 11. v2 payloads

These are the shapes added by protocol v2 (`docs/protocol.md` §13-§18). They are
not part of `UITreeNode`; they travel on the MCP gateway and the control socket.

### `Candidate`

```jsonc
{
  "node_id": "0/3/7",
  "role": "push_button",
  "name": "Search",
  "actions": ["click", "focus"],
  "bounds": [10, 20, 80, 24],
  "app": "firefox",
  "features": {"on_screen": true, "enabled": true, "visible": true, "text_overlap": 0.8}
}
```

| Field | Type | Notes |
|---|---|---|
| `node_id` | string | The only addressing a model may return. |
| `role` | string | Normalized `Role`, snake_case. |
| `name` | string | Accessible name. Untrusted content. |
| `actions` | string[] | From `UiActionBackend::actions`; may be empty. |
| `bounds` | `[f64; 4]` | Session `CoordSpace`. Read-only for the model. |
| `app` | string | Application id, for the consent card. |
| `features` | object | Deterministic scoring inputs; debugging only. |

### `CandidateList`

```jsonc
{"revision": 42, "truncated": false, "candidates": [ /* Candidate */ ]}
```

At most 32 entries. `truncated` is `true` when more qualified.

### `ActRequest` / `ActResult`

```jsonc
{"session": "agent", "node_id": "0/3/7", "action": "click", "args": {}, "revision": 42}
{"revision": 43, "method_used": "atspi", "latency_ms": 41}
```

`method_used` is `atspi` or `virtual_input`; the request never carries either.
`args` is action-specific and validated against the action's schema.

### `ConsentCard`

```jsonc
{
  "session": "agent", "server": "ui", "tool": "ui.act",
  "target": "firefox › Search — button",
  "args_summary": "click {node_id: \"0/3/7\"}",
  "risk": "mutation", "provenance": "first_party",
  "path": null, "operation": null,
  "reason": "agent wants to click Search", "tier": 1, "fingerprint": null
}
```

`risk` is `read | mutation | shell | credential | third_party`. `tier` is `1`
(general) or `2` (credential). Filesystem tools populate `path`/`operation`.

### Media frame header

```text
[u32 length][u8 kind][u8 codec][u16 reserved][payload]
```

`length` is the payload length in bytes, excluding the 8-byte header.

`kind`: `1` audio, `2` video, `3` control. `codec`: `0` s16le / none, `1` JPEG,
`2` PNG. Audio is 16 kHz mono s16le in 20 ms frames; video is one frame, max
1280×720.

### Untrusted marking

A third-party tool result is a normal MCP result plus:

```jsonc
{"untrusted": true, "server": "com.example.plugin", "fingerprint": "sha256:…"}
```

The marking is metadata. It is never stripped, and it never grants or denies
anything by itself; the gate is separate.
