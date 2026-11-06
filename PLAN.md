# Plan: local MCP host, separate agent, and the Linux actuation path

> **Status: blueprint complete, build not started.** `modules/` is
> authoritative for the design; this file records the working order and the
> follow-ups. No product code for v2 exists yet.

**Date:** 2026-11-03
**Repo:** `/mnt/shareddata/projects/agentic harness`

## Goal

Turn the harness from a read-only perception daemon with four MCP tools into the
**local host of the product's MCP servers**, with a separate reasoning process,
a real Linux action path, an isolated agent desktop, and an installable package —
without asking the end user to configure an MCP client.

## Shape

```
Qt UI ── control/media UDS ──► automatron-harness (no model, no planning)
                                  │  gate + audit + desktop sessions
                                  │  MCP host/gateway
                                  │    ├─ in-process: ui, fs, shell, memory, voice, sys
                                  │    ├─ child: third-party under bwrap+landlock+seccomp
                                  │    └─ http: remote third-party (optional)
                                  │
automatron-agent ── MCP client ──► gateway socket
   planner (remote, user key) + local grounder
```

Rules that keep it honest:

- The harness never calls a model. Candidate enumeration is deterministic.
- The agent never spawns a server and never touches the gate directly.
- The provider key lives in the agent process (Secret Service), never in the
  harness and never in a sandboxed server.
- One registry, one policy engine, one audit writer.
- A denial is a typed error, never an empty success.

## Five gates (do these first)

| # | Gate | Pass condition |
|---|---|---|
| 1 | AT-SPI coverage | 7/10 apps expose a usable tree and action; no crash on the other 3. |
| 2 | Local model | A 0.6B GGUF scores 32 candidates; top-1 beats a deterministic text-match baseline; p95 < 300 ms on CPU. |
| 3 | Agent desktop | Headless sway + virtual pointer + virtual keyboard + capture works on Ubuntu 24.04 and Fedora 40; the user's pointer never moves. |
| 4 | Sandbox | bwrap + Landlock + seccomp on Ubuntu 24.04: no `$HOME`, no socket, no session bus; JSON-RPC on stdio still works. |
| 5 | Contract freeze | `docs/protocol.md` §12-§19 and `harness-ipc` compile as one schema; the current Qt parser is unchanged. |

If Gate 1 fails, the action design changes (screenshot/VLM fallback) before the
build. If Gate 2 fails, the local model becomes planner-only with the same
closed-candidate contract. If Gate 3 fails, the fallback is Xvfb + XTest with
reduced native Wayland support.

## Build order

| Phase | Work | Modules | Depends on |
|---|---|---|---|
| 0 | Protocol v2 (additive), CI: `--workspace`, fmt, clippy, `cargo-deny`, shared JSON fixtures | `harness-ipc`, `docs/` | Gate 5 |
| 1 | Linux backend: library, `UiBackend`, `UiActionBackend`, `doctor`, `--ui-backend linux` | `backend-linux`, `backend-trait` | Gate 1 |
| 2 | `ui.candidates` + `ui.act`: re-resolve, revision, action check, gate, audit, invalidate | `ui-action`, `virtual-input` | Phase 1 |
| 3 | Registry + gateway: in-process mount over duplex, child servers, namespacing, permission hook | `mcp-host` | Phase 0 |
| 4 | Sandbox launcher: bwrap profile, Landlock, seccomp, manifest, fingerprint, escape suite | `sandbox` | Gate 4 |
| 5 | Agent binary: loop, planner adapters, keychain, cancellation, plan/transcript events | `agent` | Phase 3 |
| 6 | Local grounder: llama.cpp, verified artefacts, scoring, calibration | `model-runtime` | Gate 2 |
| 7 | Agent desktop + takeover: headless sway, input, capture, teardown | `desktop-session` | Gate 3 |
| 8 | Voice: VAD, whisper.cpp, Piper, media frames | `voice` | Phase 5 |
| 9 | Packaging: nfpm deb/rpm, user units, udev, model download, uninstall | `packaging` | Phase 7 |
| 10 | Security review: threat model, injection and escape tests, audit coverage, licence audit | all | Phase 4 |

Phases 1-2 are sequential and are the critical path. Phases 3-4 can run in
parallel with the Qt work once Phase 0 lands. Phases 5-6 can start once the
gateway serves a fixture server.

## What landed before this plan

The previous dissolve is complete: the `ui-introspection-module` source folder is
gone; the pipeline, the stdio MCP server, and the shared wire types live in this
workspace.

| Piece | Location |
|---|---|
| Workspace root | `Cargo.toml` — root package + `[workspace]`, `members = ["crates/*"]` |
| Perception pipeline | `crates/ui-introspection` + 9 stage/backend crates |
| Facade | `crates/ui-introspection/src/api.rs` |
| Role leaf | `crates/ui-introspection-role` |
| Shared wire types | `crates/harness-ipc` |
| Multi-client IPC | `src/ipc/{mod,dispatcher,protocol}.rs` |
| MCP server | `crates/mcp` — `automatron-mcp`, `rmcp =3.6.0` |
| Permission gate | `src/fs_permissions/` — 54 tests |

Decisions that still hold:

1. The MCP server is a client of the daemon; no second cache, revision, backend,
   or audit writer.
2. The daemon outlives its clients.
3. The read path has no action verbs (R1.3). Actions are `ui-action`.
4. Addressing before pruning; a budget cut is a partial tree, never an error.
5. `rullama-permission` stays at 0.12.0 and `thiserror` at 1.0.x.

## Follow-ups (not blockers)

- CI currently runs `cargo test --all-targets --locked` without `--workspace`,
  so 104 crate tests are ungated; `cargo fmt --check` fails (86 hunks in 11
  files). Fix in Phase 0 as its own mechanical commit.
- `crates/backend-linux` is a binary, not a library; `src/main.rs` still
  defaults to `--ui-backend fixture`.
- `crates/mcp` has no action tool and no gateway; `ui.candidates` and `ui.act` do
  not exist yet.
- `ui/src/HarnessIPCClient.cpp` spawns the daemon and has no audio, plan feed, or
  live view. Packaged builds must connect, not spawn.
- Wire the remaining perception conformance requirements (R2, R3, R4, R7, R8,
  R9, R10, R12, R13, R15, R16, R17, R18). Status lives in
  `crates/ui-introspection/tests/conformance/CONTEXT.md`.
- Ubuntu 24.04 restricts unprivileged user namespaces; test the distro `bwrap`
  and ship an AppArmor profile if the launcher is denied.
- `adabraka-gpui` is withdrawn from `session-lifecycle`; the Qt UI owns the tray
  and status orb. `_shared/NOTICE.md` keeps the audit record.

## Estimate

- One senior developer: 5-7 months to the packaging acceptance, with Phases 1-2
  sequential and Phases 3-4 parallel to the UI work.
- Three developers (backend, host/sandbox, agent/UI): 3-4 months, provided Gates
  1-3 pass in the first month.
- The critical path is Phase 1 (AT-SPI) and Phase 7 (agent desktop), not the LLM
  work.
