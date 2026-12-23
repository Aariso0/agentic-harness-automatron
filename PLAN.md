# Plan: local MCP host, separate agent, and the Linux actuation path

> **Status: v2 blueprint, partially landed.** [`docs/status.md`](docs/status.md)
> is the verified state of the tree; [`modules/`](modules/CONTEXT.md) is the
> design. This file records the build order, what each phase is waiting on, and
> the remaining work. It does not restate the contracts.

**Date:** 2026-12-20
**Repo:** `/mnt/shareddata/projects/agentic harness`

## Goal

Turn the harness from a read-only perception daemon with four MCP tools into the
**local host of the product's MCP servers**, with a separate reasoning process,
a real Linux action path, an isolated agent desktop, and an installable package —
without asking the end user to configure an MCP client.

## Shape

```
automatron-ui ── control UDS ──► automatron-harness (no model, no planning)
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
- The provider key lives in the reasoning component — the agent process when it
  exists, today the desktop UI's keyring entry — in the OS keyring, never in the
  harness and never in a sandboxed server.
- One registry, one policy engine, one audit writer.
- A denial is a typed error, never an empty success.
- A model chooses a `node_id` from a closed candidate list; it never emits a
  coordinate or a raw path.

## Five gates

These are the stop/go spikes from the blueprint. None of the first four has a
recorded pass yet; the evidence column says what exists today.

| # | Gate | Pass condition | Evidence today |
|---|---|---|---|
| 1 | AT-SPI coverage | 7/10 apps expose a usable tree and action; no crash on the other 3. | Not measured. `crates/backend-linux` is a dump prototype, not a `UiBackend`. |
| 2 | Local model | A 0.6B GGUF scores 32 candidates; top-1 beats a deterministic text-match baseline; p95 < 300 ms on CPU. | Not measured. `model-runtime` is not built. |
| 3 | Agent desktop | Headless sway + virtual pointer + virtual keyboard + capture works on Ubuntu 24.04 and Fedora 40; the user's pointer never moves. | Not measured. `desktop-session` and `virtual-input` are not built. |
| 4 | Sandbox | bwrap + Landlock + seccomp on Ubuntu 24.04: no `$HOME`, no socket, no session bus; JSON-RPC on stdio still works. | Not measured. `sandbox` is not built. |
| 5 | Contract freeze | `docs/api/protocol.md` §12–§19 and `harness-ipc` compile as one schema; the desktop UI decoder is unchanged. | Partial. Part II and the v2 payloads are written; the in-process gateway slice is built. No single freeze test is recorded. |

Fallbacks remain as designed: if Gate 1 fails, the action design changes to a
screenshot/VLM fallback before the build; if Gate 2 fails, the local model
becomes planner-only with the same closed-candidate contract; if Gate 3 fails,
the fallback is Xvfb + XTest with reduced native Wayland support.

## Build order and current state

| Phase | Work | Modules | State |
|---|---|---|---|
| 0 | Protocol v2 (additive), CI `--workspace`, fmt, clippy, `cargo-deny`, shared JSON fixtures | `harness-ipc`, `docs/` | Partial. Part II is written and CI runs `--workspace`; formatting is advisory and `cargo-deny` is not recorded. |
| 1 | Linux backend: library, `UiBackend`, `UiActionBackend`, `doctor`, `--ui-backend linux` | `backend-linux`, `backend-trait` | Prototype only. Reports a diagnostic shape; no `UiBackend`. |
| 2 | `ui.candidates` + `ui.act`: re-resolve, revision, action check, gate, audit, invalidate | `ui-action`, `virtual-input` | Not built. |
| 3 | Registry + gateway: in-process mount over duplex, child servers, namespacing, permission hook | `mcp-host` | In-process slice implemented and tested (12 tests). Sandboxed children, health/quarantine, and the `FsPermissionGate` hook are pending. |
| 4 | Sandbox launcher: bwrap profile, Landlock, seccomp, manifest, fingerprint, escape suite | `sandbox` | Not built. |
| 5 | Agent binary: loop, planner adapters, keychain, cancellation, plan/transcript events | `agent` | Not built. |
| 6 | Local grounder: llama.cpp, verified artefacts, scoring, calibration | `model-runtime` | Not built. |
| 7 | Agent desktop + takeover: headless sway, input, capture, teardown | `desktop-session` | Not built. |
| 8 | Voice: VAD, whisper.cpp, Piper, media frames | `voice` | Not built. |
| 9 | Packaging: Tauri deb/rpm/AppImage plus archives; then user units, udev, model download, uninstall | `packaging` | The Tauri release pipeline builds deb, rpm, AppImage, tar.gz, and zip. Signed repository, systemd units, udev rule, model download, and clean-VM upgrade/uninstall are pending. |
| 10 | Security review: threat model, injection and escape tests, audit coverage, licence audit | all | Not recorded. |

Phases 1–2 are sequential and are the critical path. Phases 3–4 can run in
parallel with the desktop UI work once Phase 0 lands. Phases 5–6 can start once the
gateway can serve a fixture server; the in-process slice is now that fixture.

The long-term memory store did not have its own phase in the original plan. It
is built in `src/memory/` and mounted in the library; it is gated like any other
file operation.

## What exists

The previous dissolve is complete: the `ui-introspection-module` source folder is
gone, and the pipeline, the stdio MCP server, and the shared wire types live in
this workspace.

| Piece | Location |
|---|---|
| Workspace root | `Cargo.toml` — root package + `[workspace]`, `members = ["crates/*"]` |
| Permission gate and daemon | `src/fs_permissions/`, `src/main.rs` — package test suite |
| Multi-client IPC | `src/ipc/{mod,dispatcher,protocol,ui,writer}.rs` |
| Perception pipeline | `crates/ui-introspection` + stage and backend crates |
| Facade | `crates/ui-introspection/src/api.rs` |
| Shared wire types | `crates/harness-ipc` |
| MCP server | `crates/mcp` — `automatron-mcp`, `rmcp =3.6.0` |
| MCP gateway | `crates/mcp-host` — in-process slice, 12 tests |
| Long-term memory | `src/memory/` — record store, selection, screen, token budget |
| Desktop UI | `crates/desktop-ui/` — Tauri palette and tray |
| Packaging | `crates/desktop-ui/tauri.conf.json` — Tauri bundle targets and payload |

Verification on 2026-12-18: `cargo test --workspace --all-targets --locked`
reported 193 passed and 0 failed. On 2026-12-19 the desktop UI gate
(`sh crates/desktop-ui/scripts/test.sh`) passed 62 unit tests (1 ignored), 4
integration tests, and 35 renderer tests, with format, clippy, and tree checks
green. The release workflow published `v0.1.0` on 2026-12-10; `release.toml`
is now `0.1.1` (unreleased), and the published `0.1.0` artifacts predate the
Tauri UI replacement.

Decisions that still hold:

1. The MCP server is a client of the daemon; no second cache, revision, backend,
   or audit writer ([D17](docs/adr/0017-the-harness-hosts-the-mcp-servers-a-separate-agent-process-reasons.md)).
2. The daemon outlives its clients.
3. The read path has no action verbs (R1.3); actions are `ui-action`.
4. Addressing before pruning; a budget cut is a partial tree, never an error.
5. `rullama-permission` stays at 0.12.0 and `thiserror` at 1.0.x
   ([D26](docs/adr/0026-security-critical-dependency-versions-are-measured-pins.md)).
6. Reads run free and are audited; mutations prompt with their exact target
   ([D20](docs/adr/0020-consent-reads-run-free-every-mutation-prompts-with-its-exact-target.md)).

## Next

The detailed open list lives in [`docs/status.md`](docs/status.md) §Open work.
The immediate sequence is:

1. Convert `crates/backend-linux` from a dump binary into a `UiBackend` and make
   `--ui-backend linux` selectable.
2. Build `ui-action`: `ui.candidates` and `ui.act`, with revision checks, action
   validation, gate, audit, and invalidation.
3. Mount the filesystem permission gate behind the gateway's policy hook and
   mount the UI server in-process.
4. Give `session-lifecycle` an explicit `start_session` and a shutdown
   primitive, then attach the tool-event feed to the UI.
5. Build the file, shell, memory, voice, and system-utility MCP servers.
6. Build the signed package repository and systemd user units on top of the
   `0.1.0` preview.

## Follow-ups (not blockers)

- `cargo fmt --all -- --check` still reports pre-existing differences in the
  root workspace. Formatting is advisory there; the blocking gate is the
  workspace test run and the desktop UI's own script enforces fmt and clippy.
- `crates/backend-linux` is a binary, not a library; `src/main.rs` still defaults
  to `--ui-backend fixture`.
- `crates/mcp` exposes the four read-only tools. Gateway passthrough for the v2
  tools is designed, not built.
- The gateway has no sandboxed child servers, no health/quarantine lifecycle, and
  no filesystem permission hook yet.
- `crates/desktop-ui` spawns the daemon when no endpoint is live and has no
  audio, plan feed, or live view. Packaged builds install it beside the harness.
- Wire the remaining perception conformance requirements (R2, R3, R4, R7–R10,
  R12, R13, R15–R18). Status lives in
  `crates/ui-introspection/tests/conformance/CONTEXT.md`.
- The documentation was reorganized under `docs/` into human sections plus
  `docs/agent-docs/` with a mandatory `INDEX.md`; the tracked references and
  tests now point at the new paths.
- Ubuntu 24.04 restricts unprivileged user namespaces; test the distro `bwrap`
  and ship an AppArmor profile if the launcher is denied.
- The `0.1.0` artifacts are unsigned and there is no apt/dnf repository yet.

## Estimate

This is the original blueprint estimate, not a re-measurement after the landed
slices.

- One senior developer: 5–7 months to the packaging acceptance, with Phases 1–2
  sequential and Phases 3–4 parallel to the UI work.
- Three developers (backend, host/sandbox, agent/UI): 3–4 months, provided Gates
  1–3 pass in the first month.
- The critical path is Phase 1 (AT-SPI) and Phase 7 (agent desktop), not the LLM
  work.
