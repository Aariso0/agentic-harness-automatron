# Project Context: Agentic Desktop Automation Harness

## Overview
The Harness is a capability layer that sits between an autonomous AI agent (the Controller) and the host operating system. It provides the agent with the ability to see the UI, interact with it via virtual input, and perform filesystem/shell operations under a strict, semi-automatic permission model.

The repository is a Cargo workspace. The root package is the `fs-permission-gate`
daemon (`automatron-harness`); every product module lives under `crates/`. The
UI perception pipeline is the largest group: a read-only `ui-introspection`
facade over an OS-agnostic backend seam, with the MCP server (`automatron-mcp`)
as its model-facing transport.

## Module Table
| Module | Purpose |
|---|---|
| `session-lifecycle` | Background process management, status UI, and kill-switch. |
| `fs-permission-gate` | Two-tier scoped-consent: General Consent Gate for out-of-scope paths, Credential Gate for high-risk and denied paths. |
| `file-command-exec` | Filesystem and shell primitives. |
| `ui-introspection` | Read-only perception: bounded walk, normalization, addressing, pruning, `get_ui_tree` and `find_element`. |
| `mcp` | MCP server over stdio; a stateless client of the daemon's UI tools. Owns no cache, no backend, no revision. |
| `virtual-input` | Virtual mouse and keyboard control interface. |
| `long-term-memory` | Durable, token-bounded knowledge store that outlives a session. The harness stores and serves; the controller decides what is worth remembering. |

## Workspace Layout
| Path | What it holds |
|---|---|
| `Cargo.toml` | Root package + `[workspace]`; shared versions and lints. |
| `src/` | The `fs-permission-gate` daemon, IPC transport, and long-term-memory store. |
| `crates/ui-introspection*` | The facade, role vocabulary, and shared error leaf. |
| `crates/backend-*` | OS seam, deterministic fixture, and the Linux AT-SPI2 prototype. |
| `crates/{tree-walker,node-arena,normalizer,tree-pruner,query-engine}` | Pipeline stages. |
| `crates/harness-ipc` | `UiRequest` / `UiResponse` / `WireError`, shared by daemon and MCP. |
| `crates/mcp` | `automatron-mcp` binary and tool router. |
| `docs/` | Requirements, protocol, wire schema, testing procedure, decisions, dependency audit. |

## Definition of "Done"
A module is considered **done** (`implemented`) when its module card provides:
1. An exact, named tech stack (libraries and versions).
2. A complete file and folder layout.
3. A concrete setup sequence for the implementing agent.
4. A verified connection map (consumes/produces) that allows another agent to build it in isolation.
5. Executable evidence: a test target that asserts the requirement, not a
   pre-declared empty file.
