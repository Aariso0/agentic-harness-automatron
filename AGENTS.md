# Agentic Desktop Automation Harness

Capability layer bridging autonomous AI agents and the host operating system with strict, semi-automatic permission gating and UI automation.

Built on ICM: folders carry sequencing, hierarchy carries context, files carry state. The structure is the documentation.

## Where things live

| Path | Role | What it holds |
|---|---|---|
| `CONTEXT.md` | Catalog | Root context and module overview |
| `_index/` | Catalog | [Module status](_index/MODULES.md) and [connections](_index/CONNECTIONS.md) |
| `_shared/` | Factory | [Project constraints](_shared/project-constraints.md) |
| `_templates/` | Factory | Starter templates for module cards |
| `modules/` | Specs | Blueprint cards for all harness modules |
| `config/` | Factory | [Permissions baseline & policies](config/CONTEXT.md) (`permissions.json`) |
| `src/permissions/` | Code | [Permission gate implementation](src/permissions/CONTEXT.md) |
| `audit/` | Product | [Durable audit trail](audit/CONTEXT.md) (`audit.log`) |

## Route by task

| If you want to | Go to | Then check |
|---|---|---|
| Inspect module requirements & architecture | `modules/permission-gate.md` | Tech stack, connections, layout |
| Modify baseline allowed/denied paths | `config/CONTEXT.md` | `config/permissions.json` |
| Work on permission gate logic | `src/permissions/CONTEXT.md` | `src/permissions/mod.rs` |
| Audit access decisions & security logs | `audit/CONTEXT.md` | `audit/audit.log` |
| Check project-wide constraints | `_shared/project-constraints.md` | Non-negotiable safety rules |

## Rules

1. Every folder states its purpose in `CONTEXT.md`.
2. Factory configuration (`config/`, `_shared/`) is isolated from Product artifacts (`audit/`).
3. `denied_paths` strictly override all allowed paths.
4. All permission decisions must be synchronously persisted to `audit/audit.log`.
