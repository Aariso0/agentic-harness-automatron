# Project Context: Agentic Desktop Automation Harness

## Overview
The Harness is a capability layer that sits between an autonomous AI agent and
the host operating system. It provides the agent with the ability to see the UI,
act on it, run shell and filesystem operations, remember across sessions, and be
heard — all under a strict, semi-automatic permission model with a synchronous
audit trail.

Three processes make the product:

1. **`automatron-harness`** — the daemon. Owns perception, action, desktop
   sessions, the permission gate, the audit trail, and the **MCP host**. It never
   calls a model.
2. **`automatron-agent`** — the reasoner. Owns the agent loop, the planner
   adapters, the local decision grounder, and the MCP client. It holds the
   provider key; the harness never sees it. Until the crate exists, the desktop
   UI holds the keyring entry.
3. **`automatron-ui`** (`crates/desktop-ui`) — the operator surface. A Tauri
   palette that shows state, streams the answer and activity, answers consent
   requests, and carries the emergency stop. The tray is always present: red when
   idle, blue while working, grey when stopped or offline.

The repository is a Cargo workspace. The root package is the
`fs-permission-gate` daemon (`automatron-harness`); every product module lives
under `crates/`. The UI perception pipeline is the largest group: a read-only
`ui-introspection` facade over an OS-agnostic backend seam, with `ui-action` as
the only action facade and `mcp-host` as the single model-facing endpoint.

## Module Table
| Module | Purpose |
|---|---|
| `session-lifecycle` | Process lifecycle, single instance, ordered shutdown, and the global kill switch. Emits `session_state`; the UI draws it. |
| `mcp-host` | Registry and aggregated MCP gateway over one Unix socket; in-process first-party servers, sandboxed children, dynamic `tools/list`, permission hook. |
| `agent` | Separate reasoning process: loop, planner adapters, BYO key, budgets, cancellation. Never spawns a server or touches the gate. |
| `model-runtime` | Bundled local decision grounder over a closed candidate list; calibrated scoring, planner fallback, verified model artefacts. |
| `fs-permission-gate` | One policy point for every tool: two-tier filesystem consent plus per-tool risk classes, session grants, typed denials, synchronous audit. |
| `file-command-exec` | Filesystem and shell primitives. |
| `ui-introspection` | Read-only perception: bounded walk, normalization, addressing, pruning, `get_ui_tree` and `find_element`. |
| `ui-action` | `ui.candidates` (deterministic, ≤32) and `ui.act` (node + action + revision). The only path from a decision to a mutation. |
| `virtual-input` | Pointer and keyboard injection into the agent desktop's seat, or the user's seat during explicit takeover. |
| `desktop-session` | Nested headless compositor with its own seat, curated apps, live-view frames, and explicit takeover. |
| `sandbox` | `bwrap` + Landlock + seccomp launcher for third-party MCP servers; manifest, fingerprint, escape suite. |
| `voice` | Local STT/TTS and VAD; `voice.transcribe` / `voice.speak`; no audio leaves the host. |
| `packaging` | Signed deb/rpm repo, systemd user units, udev rule, model download, clean-VM upgrade and uninstall. |
| `mcp` | stdio adapter over the gateway for external MCP clients; owns no registry, cache, or policy. |
| `long-term-memory` | Durable, token-bounded knowledge store that outlives a session. The harness stores and serves; the controller decides what is worth remembering. |

## Workspace Layout
| Path | What it holds |
|---|---|
| `Cargo.toml` | Root package + `[workspace]`; shared versions and lints. |
| `src/` | The `fs-permission-gate` daemon, IPC transport, lifecycle, and long-term-memory store. |
| `crates/ui-introspection*` | The facade, role vocabulary, and shared error leaf. |
| `crates/backend-*` | OS seam (`UiBackend` + `UiActionBackend`), deterministic fixture, and the Linux AT-SPI2 backend. |
| `crates/{tree-walker,node-arena,normalizer,tree-pruner,query-engine}` | Pipeline stages. |
| `crates/ui-action` | Candidate enumeration and safe actuation. |
| `crates/{desktop-session,virtual-input}` | Agent desktop and input injection. |
| `crates/{mcp-host,sandbox}` | MCP registry/gateway and the server sandbox. |
| `crates/{agent,model-runtime,voice}` | Reasoning, local grounding, and audio. |
| `crates/harness-ipc` | `UiRequest` / `UiResponse` / `WireError` and the v2 control messages, shared by daemon, gateway, and agent. |
| `crates/mcp` | `automatron-mcp` stdio adapter. |
| `crates/desktop-ui/` | `automatron-ui` Tauri palette and tray; its own Cargo workspace. |
| `scripts/` | Release helpers; `release-metadata.sh` reads `release.toml`, and `sync-version.sh` stamps it into the Cargo manifests. |
| `config/` | Permission baseline and policies. |
| `audit/`, `memory/` | Runtime product artifacts (gitignored). |
| `docs/` | Human docs in `architecture/`, `development/`, `api/`, `features/`, `operations/`, `adr/`; top-level `requirements.md` and `status.md`; agent docs in `agent-docs/` indexed by `agent-docs/INDEX.md`. |

## Definition of "Done"
A module is considered **done** (`implemented`) when its module card provides:
1. An exact, named tech stack (libraries and versions).
2. A complete file and folder layout.
3. A concrete setup sequence for the implementing agent.
4. A verified connection map (consumes/produces) that allows another agent to build it in isolation.
5. Executable evidence: a test target that asserts the requirement, not a
   pre-declared empty file.
