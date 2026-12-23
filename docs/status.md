# Status

The verified state of the tree and the work that remains open. This page is
updated when the state changes; it is not a change log. Chronology is in
[`history.md`](agent-docs/investigations/history.md), and the contracts are in
[`README.md`](README.md).

---

## What exists

| Layer | State |
|---|---|
| Permission gate and daemon (`src/`) | Built. Filesystem decisions, audit append, IPC request/response, session grants |
| IPC transport (`src/ipc/`) | Built. Multi-client daemon with typed envelopes and request ids |
| UI introspection pipeline (`crates/`) | Built. Facade, walker, arena, normalizer, pruner, query engine, encoder, cache |
| Fixture backend | Built. Deterministic records for tests |
| Linux AT-SPI2 backend | Prototype. Reports a diagnostic shape; does not implement `UiBackend` yet |
| MCP server (`crates/mcp`) | Built. `rmcp` stdio server, stateless client of the daemon |
| MCP gateway (`crates/mcp-host`) | Built. Registry, allow-list policy, aggregated socket |
| Long-term memory (`src/memory/`) | Built. Record store, selection, screen, token budget; mounted in the library |
| Desktop UI (`crates/desktop-ui`) | Built. Tauri palette and tray, clean-room; Rust socket/endpoint/state/LLM tests plus renderer tests. Claude-style sessions sidebar with `New chat`, persistent per-session history, resizable window with edge and corner handles, scrollable conversation, bottom composer, Markdown-assistant replies, and provider settings; keys/settings live in the OS keyring (OpenAI, Anthropic, OpenRouter, OpenAI-compatible) |
| Packaging | Release pipeline targets deb, rpm, AppImage, tar.gz and zip from the Tauri UI. `release.toml` is `0.1.1`; the latest published preview is `v0.1.0` (2026-12-10), which predates the UI replacement |

`cargo test --workspace --all-targets --locked` reported 193 passed and 0 failed
on 2026-12-18. The desktop UI adds 67 Rust tests (63 unit, one ignored, plus 4
integration) and 35 renderer tests; the command is in
[`testing.md`](development/testing.md). The provider HTTP path is tested against a local
mock OpenAI-compatible server; the four-state screenshot check is manual or
headless, not part of the gate. The release workflow ran the full
suites and published `v0.1.0` on 2026-12-10, before the UI replacement. Bumping
`release.toml` to `0.1.1` has not been released yet. The
packaging contract is in [`release.md`](operations/release.md).

---

## Open work

1. Implement `UiBackend` for `crates/backend-linux` and make it selectable.
2. Write the remaining conformance tests: R2, R3, R4, R7–R10, R12, R13,
   R15–R18.
3. Give `session-lifecycle` an explicit `start_session` and a shutdown
   primitive.
4. Fix `InvalidQuery` rendering so it shows a plain span instead of a Rust
   `Debug` value.
5. Mount the filesystem permission gate behind the gateway's policy hook.
6. Mount the gateway's UI server on the in-process tree to remove the extra IPC
   hop.
7. Publish the first release built with the Tauri UI.
8. Decide the shell authorization path and the mapping from a refusal to an MCP
   error code.
9. Build the file, shell, memory, voice, and system-utility MCP servers.
10. Build the signed package repository and systemd user units. The unsigned
    0.1.0 artifacts are in [`release.md`](operations/release.md).

---

## Open questions

These are unresolved and make the documents that depend on them provisional.

| # | Question | Documents affected |
|---|---|---|
| 1 | Which extraction engine? | [`schema.md`](api/schema.md) §6 (`NodeId` shape), [`dependencies.md`](development/dependencies.md) §4 |
| 2 | Latency budget per call | Root README performance table |
| 3 | Hidden versus collapsed elements | [`schema.md`](api/schema.md) §5 (`v` field semantics) |
| 4 | Change subscriptions | [`protocol.md`](api/protocol.md) — no subscription method yet |
| 5 | Untrusted-content marking | [`schema.md`](api/schema.md) §7 — the `u` field is a proposal |
| 6 | Chromium and Electron coverage | [`requirements.md`](requirements.md) R3.4 assumes it holds |
| 7 | Sensitive values in snapshots | [D14](adr/0014-untrusted-text-includes-secrets.md) — proposed |

---

## Known side effects

- Test runs append to the real `audit/audit.log`, because the audit path is not
  redirected in tests.
- `cargo fmt --all -- --check` reports pre-existing differences in the root
  workspace. Formatting is advisory there; `cargo test --workspace
  --all-targets --locked` is the blocking gate. The desktop UI is formatted and
  linted with `-D warnings` by its own test script.
- The desktop UI needs the WebKitGTK ABI, GTK, and a tray host at run time; the
  versions are in [`technology-stack.md`](architecture/technology-stack.md). Without a StatusNotifier/AppIndicator
  host the palette runs but cannot be summoned from a tray.
- A saved provider key needs a running Secret Service collection; otherwise the
  key is session-only. The provider HTTP path is tested against a local mock
  OpenAI-compatible server (base URL, optional key, reply, redacted error). A
  live call to an external provider still needs a real key and network. The
  ignored keyring test asserts the read/write/clear path against the real
  keyring.
- `THIRD_PARTY_LICENSES/` covers the root and desktop UI lockfiles. Regenerate
  it with `python3 scripts/generate-third-party-licenses.py` after dependency
  changes (after the crates have been fetched into the local Cargo registry).
- The absolute permission floor is measured against `rullama-permission`
  0.12.0. Do not bump it without re-measuring. See
  [D26](adr/0026-security-critical-dependency-versions-are-measured-pins.md).
