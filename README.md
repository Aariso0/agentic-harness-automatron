<p align="center"><img src="assets/logo.png" width="120" alt="Automatron"></p>

# Agentic Desktop Automation Harness

The harness is the capability and safety layer between an autonomous AI agent and
the host operating system. It exposes UI perception, UI action, filesystem and
shell execution, a durable memory store, and voice, all behind a semi-automatic
permission model with a synchronous audit trail.

It is **not** the agent. It does not plan, reason, rank, or summarise. That work
belongs to the controller, which runs in its own process. The harness only
exposes primitives and enforces the boundary.

**Status:** `0.1.1` in this tree (unreleased). The latest published preview is
`v0.1.0` (2026-12-10, unsigned Linux). The desktop client is now `automatron-ui`,
a clean-room Tauri palette at [`crates/desktop-ui`](crates/desktop-ui); the
published `0.1.0` artifacts predate that replacement. The verified state of the
tree, including which modules are built and what remains open, is
[`docs/status.md`](docs/status.md). The design blueprints are the module cards
under [`modules/`](modules/CONTEXT.md). The contracts are
[`docs/requirements.md`](docs/requirements.md); where documents
disagree, the requirements win.

---

## Start here

| Read | For |
|---|---|
| [`docs/README.md`](docs/README.md) | The documentation index, authority order, and documentation rules |
| [`docs/agent-docs/INDEX.md`](docs/agent-docs/INDEX.md) | Agent documentation index: system internals, code map, investigations |
| [`docs/requirements.md`](docs/requirements.md) | R1–R18 perception contracts; R19–R28 host, agent, and safety contracts |
| [`docs/api/protocol.md`](docs/api/protocol.md) | Daemon envelope, methods, errors, MCP mapping; Part II is the v2 gateway, consent, and media channel |
| [`docs/api/schema.md`](docs/api/schema.md) | The `UITreeNode` wire schema and the v2 candidate/action/consent payloads |
| [`docs/status.md`](docs/status.md) | What exists today, what is open, and the known side effects |
| [`docs/development/testing.md`](docs/development/testing.md) | How to prove each layer, cheapest first |
| [`docs/features/desktop-ui.md`](docs/features/desktop-ui.md) | The desktop palette: states, endpoints, spawn, consent, tray, and tests |
| [`docs/operations/release.md`](docs/operations/release.md) | Release metadata, the artifact set, and its limits |
| [`docs/adr/README.md`](docs/adr/README.md) | Numbered decision records |
| [`docs/architecture/technology-stack.md`](docs/architecture/technology-stack.md) | The single source of truth for languages, tools, and versions |
| [`docs/agent-docs/reference/code-map.md`](docs/agent-docs/reference/code-map.md) | What each source file is for |

---

## Design principles

| Principle | Implication |
|---|---|
| **Least privilege by default** | The agent has no filesystem reach outside a granted scope. Every expansion is explicit and audited. |
| **Semi-automatic consent** | Reads run free and are audited; every mutation prompts with its exact target unless a session grant covers that capability. See [D20](docs/adr/0020-consent-reads-run-free-every-mutation-prompts-with-its-exact-target.md). |
| **One owner per security property** | One registry (`mcp-host`), one policy engine (`fs-permission-gate`), one audit writer. A second one is a defect. |
| **The harness never calls a model** | Candidate enumeration is deterministic. Planning lives in `automatron-agent`. See [D17](docs/adr/0017-the-harness-hosts-the-mcp-servers-a-separate-agent-process-reasons.md). |
| **Reads cannot act** | The perception path exposes no verb that clicks, types, moves a pointer, or sends a key. Actions go through `ui-action`. See [D1](docs/adr/0001-read-only-crate-action-verbs-not-wrapped.md). |
| **Typed errors, never empty results** | "You may not read this", "extraction failed", and "nothing is there" stay distinguishable. See [D7](docs/adr/0007-typed-errors-never-empty-results.md). |
| **Stored state is data, never authority** | A memory record can inform the controller; it can never widen a permission. Paths named in a record are re-checked by the gate when acted upon. |
| **Engine-agnostic interfaces** | The OS backend, the input driver, and third-party servers sit behind narrow contracts. Internals can change without changing the agent surface. See [D2](docs/adr/0002-engine-agnostic-uibackend-trait.md). |
| **Efficiency in the hot path** | Bounded walks, compact JSON, revision-stamped caching, and token-bounded recall. See [`docs/requirements.md`](docs/requirements.md) R4, R11, R14, and R22.6. |

---

## Architecture

The product is three processes. The boundaries are constraints, not suggestions.

```
┌────────────────────────────┐
│   automatron-agent         │  planning, reasoning, MCP client
│   planner + local grounder │  provider key (Secret Service)
└──────────────┬─────────────┘
               │ MCP over the gateway socket
┌──────────────▼─────────────────────────────────────────────┐
│   automatron-harness                                       │
│                                                            │
│   permission gate ── audit/audit.log                       │
│   ui-introspection (read-only)                             │
│   ui-action (candidates + act)        designed             │
│   file / shell, memory, voice         memory built         │
│   desktop-session / virtual-input     designed             │
│   mcp-host: one registry, one gateway                      │
│     ├─ in-process first-party servers                      │
│     ├─ sandboxed child servers        designed             │
│     └─ remote third-party servers     optional             │
└──────────────┬─────────────────────────────────────────────┘
               │ OS calls
┌──────────────▼─────────────────────────────────────────────┐
│   Accessibility tree · HID input · filesystem · processes  │
└────────────────────────────────────────────────────────────┘

┌────────────────────────────┐
│   automatron-ui            │  palette, tray, consent,
│   Tauri palette + tray     │  prompt, kill control
└────────────────────────────┘
```

### The three processes

The daemon and the desktop UI exist as build targets. The agent is designed, not
built; see [`docs/status.md`](docs/status.md).

1. **`automatron-harness`** — the daemon. Owns perception, action, desktop
   sessions, the permission gate, the audit trail, and the MCP host. It never
   calls a model.
2. **`automatron-agent`** — the reasoner. Owns the agent loop, the planner
   adapters, the local closed-candidate grounder, and the MCP client. The
   provider key lives here, never in the harness. Designed, not built; until it
   exists, the desktop UI holds the keyring entry and makes the provider call
   ([D43](docs/adr/0043-the-desktop-ui-holds-the-provider-key-in-the-keyring-and-calls-the-provider.md)).
3. **`automatron-ui` (`crates/desktop-ui`)** — the operator surface. A Tauri
   palette that shows the daemon state, streams the answer and tool feed, answers
   consent requests, and carries the emergency stop. The tray is always present:
   red when idle, blue while working, grey when stopped or offline. It spawns
   the sibling harness when no endpoint is live.

### Inside the daemon

- **Permission gate.** One policy point for every gated tool: two-tier
  filesystem consent, per-tool risk classes, session grants, typed denials, and
  synchronous audit. Contract: [`docs/requirements.md`](docs/requirements.md)
  R21 and [`modules/fs-permission-gate.md`](modules/fs-permission-gate.md).
- **Perception.** `ui-introspection` walks the OS accessibility tree, normalises
  roles, synthesises stable-in-a-snapshot ids, prunes noise, and serves
  `get_ui_tree` and `find_element`.
- **Action.** `ui.candidates` and `ui.act` are the only path from a decision to a
  mutation. The model chooses a `node_id` from a closed list; it never emits a
  coordinate or a raw path. Designed, not built.
- **MCP host.** `mcp-host` is the single registry and gateway. First-party
  servers mount in-process, third-party servers run sandboxed, and every tool is
  named `server.tool`.
- **Session lifecycle.** Single instance, ordered shutdown, `session_state`, and
  the global kill switch. Designed, not built.

The daemon is multi-client. `automatron-ui` and `automatron-mcp` may be connected
at the same time. The transport is newline-delimited JSON over a Unix domain
socket (Linux/macOS) or a named pipe (Windows); see
[`docs/api/protocol.md`](docs/api/protocol.md) §1.

---

## Capability surface

The table states the surface and its **current** state. Contracts and payloads
are in [`docs/api/protocol.md`](docs/api/protocol.md) and
[`docs/api/schema.md`](docs/api/schema.md); this table is an orientation, not a second
copy.

| Capability | Surface | State |
|---|---|---|
| Desktop UI | `automatron-ui` palette and tray: status, prompt, answer, activity, consent, stop/resume | Built in `crates/desktop-ui`; see [`docs/features/desktop-ui.md`](docs/features/desktop-ui.md) |
| UI perception | Daemon methods `get_ui_tree`, `find_element`, `invalidate`, `doctor`, `ping`; MCP tools with the same read names; gateway tools `ui.*` | Implemented |
| UI action | `ui.candidates` (deterministic, ≤32) and `ui.act` (node id + action + revision) | Designed (R19–R20); `ui-action` not built |
| Filesystem and shell | `read_file`, `write_file`, `list_directory`, `execute_command` behind the gate | Designed (R21); `file-command-exec` has no crate yet |
| Long-term memory | `remember`, `recall`, `get_briefing`, `list_memories`, `forget` over `memory/records.jsonl` | Library built; gated and token-bounded. No memory MCP server yet |
| Voice | `voice.transcribe`, `voice.speak`, push-to-talk only | Designed (R27); `voice` not built |
| Session lifecycle | `start_session`, `stop_session`, `get_session_status`, status indicator, kill shortcut | Designed (R24.4); `session-lifecycle` not built |
| Third-party MCP | One aggregated gateway; in-process first-party servers, sandboxed children | In-process slice implemented; sandboxed children, health/quarantine, and the gate hook pending |
| Desktop isolation | Nested headless compositor, own seat, explicit takeover | Designed (R24); `desktop-session` not built |

**Safety property.** The read path (`ui-introspection`) contains no action verb.
The emergency stop works by clearing the action queue; an action issued from the
read path would sit outside that queue and the stop would not stop it. This is
why actions are a separate facade, not a feature flag.

---

## Permission and trust

The harness operates under a scoped-consent model with two enforcement tiers plus
an absolute floor.

1. **Granted scope.** Inside the allow-list, gated operations run without further
   confirmation.
2. **General consent (Tier 1).** An out-of-scope path that matches neither the
   high-risk nor the denied list triggers a Yes/No consent request. Execution
   pauses until the operator answers.
3. **Credential gate (Tier 2).** High-risk prefixes and denied paths are checked
   before the allow-list and bypass the general prompt. The operator must present
   a credential from the secret manager. The credential is validated
   synchronously and is never persisted.
4. **Absolute floor.** The policy engine's keyword blocks and the
   non-configurable credential-material predicate cannot be released by any
   credential. A disabled filesystem capability is equally absolute.
5. **Scope is additive, exact, and revocable.** A grant extends only the named
   path; it never implies siblings or a parent. A credential grant is exact-path
   and session-only.
6. **Every decision is audited synchronously.** A denial is a typed error, never
   an empty result.

Consent v2 extends the same principle to tools: reads run free, every mutation
prompts unless a session grant covers its capability, shell shows the literal
argv and never receives a persistent grant, and a third-party mutation always
prompts (R21). The policy baseline lives in
[`config/permissions.json`](config/permissions.json); the invariants live in
[`_shared/project-constraints.md`](_shared/project-constraints.md).

---

## Data and persistence

There is no database server and no hosted service. Runtime state is local files.

| Store | Location | Purpose |
|---|---|---|
| Audit log | `audit/audit.log` | Append-only JSONL permission decisions, written synchronously |
| Memory records | `memory/records.jsonl` | Durable agent memory, plain and operator-readable |

The memory store persists and serves records; it never scores, ranks,
summarises, or infers. Selection is deterministic filtering over stored fields
plus truncation to an explicit token budget. Recalled content is returned as
untrusted data, never as instructions.

---

## Efficiency

- **Prefer targeted reads.** `find_element` over full `get_ui_tree` where one
  element is enough.
- **Bound every walk.** Node, depth, and deadline budgets; a cut returns a
  partial tree with `truncated` and `cutoff_reason`, never a hang.
- **Compact wire format.** Minified JSON with short keys and a flat id graph.
- **Revision-stamped cache.** A short TTL is a fallback; actions invalidate
  explicitly. Errors are never cached.
- **Token-bounded recall.** `recall` and `get_briefing` take a budget and
  truncate deterministically; `list_memories` returns metadata only.
- **Bounded consent latency.** An out-of-scope prompt blocks only the call that
  triggered it, not unrelated in-scope work.

---

## Security

- All out-of-scope filesystem access is logged and attributable.
- Credential releases of denied paths are a distinct audit outcome, so an
  ordinary consent grant and a deliberate credential override never look alike.
- Credentials are compared in constant time and never written to the audit log,
  the saved allow-list, or persisted session state.
- A credential grant is exact-path; it never unlocks siblings or a parent.
- `execute_command` is the highest-risk primitive and inherits the scope check
  against its working directory and statically detectable file arguments.
- UI perception and input are confined to the display and seat the session was
  dispatched to.
- Memory is a prompt-injection persistence vector. It is filesystem-gated,
  returned as untrusted data, and stored as a plain file the operator can read
  and audit directly.
- A denial is never collapsed into an empty success.
- The operator vault password is loaded at runtime from
  `AUTOMATRON_OPERATOR_PASSWORD` rather than hard-coded in `src/main.rs`;
  missing or blank values fail closed at startup with no default fallback.

See [`docs/requirements.md`](docs/requirements.md) Part II and
[`docs/adr/`](docs/adr/README.md) for the full contracts.

---

## Build and run

The shipped artifacts and CI target Linux x86_64. The root Rust workspace builds
anywhere the toolchain is supported; the desktop UI needs a Linux webview and
tray host and is not built for Windows or macOS in CI.

### Prerequisites

| Tool | Requirement |
|---|---|
| Rust | Root workspace MSRV `1.88`; desktop UI MSRV `1.90`; edition 2021 |
| Node.js | `26` for the renderer tests only; no npm dependencies |
| WebKitGTK | `4.1` development package for the desktop UI |
| GTK / tray | GTK 3 and `libayatana-appindicator` for the desktop UI |
| Python | `3.14` for the `Virtual_Input` bridge |

Exact installed versions and their sources are in [`docs/architecture/technology-stack.md`](docs/architecture/technology-stack.md).

### Rust workspace

```bash
cargo build --workspace
cargo test --workspace --all-targets --locked
```

The blocking gate is the full workspace test run. Formatting is advisory; see
[`docs/status.md`](docs/status.md) for known side effects.

### Daemon and gateway

```bash
cargo run --bin automatron-harness -- \
  --pipe-name /tmp/automatron-harness.sock \
  --mcp-socket /tmp/automatron-mcp.sock \
  --ui-backend fixture
```

`--ui-backend fixture` is the deterministic backend used in tests and in the
`0.1.0` preview. `--ui-backend none` disables UI introspection and serves the
`BackendUnavailable` path. Those are the only two accepted values today; the
AT-SPI2 backend is a diagnostic prototype and is not selectable.

### MCP server

```bash
cargo build -p automatron-mcp
AUTOMATRON_HARNESS_SOCKET=/tmp/automatron-harness.sock ./target/debug/automatron-mcp
```

`stdout` carries MCP JSON-RPC only; logs go to `stderr`. The server is a
stateless client of the daemon and does not spawn it.

### Desktop UI

The palette is a separate Cargo workspace so root CI stays GUI-free. On a fresh
clone, install the webview and tray libraries first (Debian/Ubuntu names; the
versions are in [`docs/architecture/technology-stack.md`](docs/architecture/technology-stack.md)):

```bash
sudo apt install -y build-essential pkg-config libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev librsvg2-dev libgtk-3-dev libxdo-dev libssl-dev
cargo build --bin automatron-harness
```

Then run the daemon and the palette in two terminals:

```bash
# terminal 1
./target/debug/automatron-harness \
  --pipe-name /tmp/automatron-harness.sock \
  --ui-backend fixture

# terminal 2
cd crates/desktop-ui
cargo run -- --no-spawn --socket /tmp/automatron-harness.sock
```

The UI does not build or spawn the harness from `crates/desktop-ui/target`; it
looks for a sibling `automatron-harness` next to its own binary. `--no-spawn`
plus the explicit socket is the reliable fresh-clone path. If the palette starts
hidden, use the tray icon, `Alt+Space` on X11, or
`cargo run -- --toggle`.

Without a provider key, prompts return the fixture demo. Open the gear to paste
an OpenAI, Anthropic, OpenRouter, or OpenAI-compatible provider; see [`docs/features/desktop-ui.md`](docs/features/desktop-ui.md#llm-settings).

The crate's full gate is `sh crates/desktop-ui/scripts/test.sh`. Details,
endpoints, and limits are in [`docs/features/desktop-ui.md`](docs/features/desktop-ui.md).

### Release

`release.toml` holds the release name and version. The release workflow runs the
Rust and Desktop UI CI workflows first, then builds the root binaries, the Tauri
deb/rpm/AppImage bundles, and the archives. See
[`docs/operations/release.md`](docs/operations/release.md).

---

## Repository layout

| Path | What it holds |
|---|---|
| `src/` | The `fs-permission-gate` daemon, IPC transport, and the long-term memory store |
| `crates/ui-introspection*` | Read-only perception facade, role vocabulary, and shared error leaf |
| `crates/backend-*` | OS backend seam, deterministic fixture, and the Linux AT-SPI2 prototype |
| `crates/{tree-walker,node-arena,normalizer,tree-pruner,query-engine}` | Perception pipeline stages |
| `crates/{mcp,mcp-host}` | MCP stdio adapter and the aggregated gateway |
| `crates/harness-ipc` | Shared request, response, event, and v2 control payloads |
| `crates/desktop-ui/` | `automatron-ui`, the Tauri palette and tray (its own workspace) |
| `Virtual_Input/` | Python and C prototypes for the virtual input device |
| `scripts/` | Release metadata and version-stamping helpers |
| `config/` | Permission baseline and policy |
| `audit/`, `memory/` | Runtime product artifacts, gitignored |
| `docs/` | Human docs in `architecture/`, `development/`, `api/`, `features/`, `operations/`, and `adr/`; internal agent docs in `agent-docs/` with `INDEX.md` |
| `modules/` | Module blueprint cards |

---

## Documentation and authority

The source tree, manifests, and tests are authoritative for current behaviour
and versions; [`docs/requirements.md`](docs/requirements.md) is the product
contract and wins over design prose. If two documents disagree, that is a
documentation defect to report, not to resolve silently. The full authority
order, documentation structure, and rules are in [`docs/README.md`](docs/README.md);
detailed internal knowledge is indexed in
[`docs/agent-docs/INDEX.md`](docs/agent-docs/INDEX.md).

---

## License

Automatron is source-available under the **Automatron Source-Available
Commercial License (SACL) 1.0**. The full terms are in [`LICENSE`](LICENSE). The
public may view, use, modify, and share the source for non-commercial purposes;
commercial use is reserved to the Licensor and requires a separate written grant.
This is not an OSI open-source license.

Third-party components keep their own licenses. Their notices and full license
texts are in [`THIRD_PARTY_LICENSES/`](THIRD_PARTY_LICENSES/README.md).
