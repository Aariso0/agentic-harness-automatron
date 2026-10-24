# Plan: dissolve `ui-introspection-module` into the harness

> **Status: complete.** The source folder is deleted; the pipeline, the MCP
> server, and the shared wire types live in this workspace. `modules/` is
> authoritative for the design. This file records the change and the follow-ups
> it deliberately leaves open.

**Date:** 2026-10-23
**Repo:** `/mnt/shareddata/projects/agentic harness`

## Goal

Absorb the `ui-introspection-module` repository as a **dissolve**, not a vendor
or a submodule, and give the controller a working MCP tool surface over the
read-only perception pipeline.

## What landed

| Piece | Location | Evidence |
|---|---|---|
| Workspace root | `Cargo.toml` — root package + `[workspace]`, `members = ["crates/*"]` | `cargo test --workspace` |
| Perception pipeline | `crates/ui-introspection` + 9 stage/backend crates | 29 unit tests + conformance suites |
| Facade | `crates/ui-introspection/src/api.rs` — `get_ui_tree`, `find_element`, `invalidate`, `doctor` | R1 conformance |
| Role leaf | `crates/ui-introspection-role` | Breaks the normalizer→core cycle |
| Shared wire types | `crates/harness-ipc` — `UiRequest`, `UiResponse`, `WireError` | Serde tests |
| Multi-client IPC | `src/ipc/{mod,dispatcher,protocol}.rs` | Real-socket e2e |
| MCP server | `crates/mcp` — `automatron-mcp`, `rmcp =3.6.0` | `tests/mcp_e2e.rs` |
| Module cards | `modules/ui-introspection/ui-introspection.md`, `modules/ui-introspection/mcp.md` | — |
| License note | `LICENSE` — `LicenseRef-Proprietary` | Workspace manifests |

## Non-negotiable decisions

1. **The MCP server is a stateless client of the daemon.** It owns no cache, no
   revision, no backend, and no permission logic. One cache and one audit trail.
2. **The daemon outlives its clients.** Multiple clients (Qt UI + MCP) connect
   concurrently; a disconnect ends only that client's task.
3. **The read path has no action verbs.** R1.3 is asserted by scanning every
   `pub fn` in the core crate, not by testing one function.
4. **Addressing before pruning.** Structural ids are assigned on the normalized
   tree; pruned parents hoist their children without changing surviving ids.
5. **A budget cut is a partial tree with `truncated: true`**, never a timeout
   error. `skipped` and `collapsed` are always reported.

## Follow-ups (not blockers)

- Wire the remaining conformance requirements: R2, R3, R4, R7, R8, R9, R10,
  R12, R13, R15, R16, R17, R18. Status lives in
  `crates/ui-introspection/tests/conformance/CONTEXT.md`; targets are declared
  when written, never pre-declared empty.
- Implement `UiBackend` for `backend-linux`. It is an AT-SPI2 prototype today
  and is not selected by the daemon.
- Make `backend-win` and `backend-macos` real, matching the cards.
- Give `session-lifecycle` an explicit `start_session` / shutdown primitive so
  the MCP error hint points at a real tool and the daemon stops on more than
  SIGINT.
- Add the MCP server to the controller's configuration and document the exact
  client config in the README.
- CI: `cargo test --all-targets --locked` and `cargo clippy --all-targets`.
