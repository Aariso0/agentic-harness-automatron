# Module Status

Blueprint status mirrors each card's frontmatter. `[x]` = implemented in the
repository; `[ ]` = designed and not yet built. Code reality is stated on the
card; an `[x]` module with a `drafted` design addition says so in its line.

## Host and reasoning
- [x] mcp-host: Registry and one aggregated MCP gateway; in-process first-party servers, dynamic `tools/list`, permission hook. [IN-PROCESS SLICE IMPLEMENTED & TESTED, 12 tests] Sandboxed children, health/quarantine, and the `FsPermissionGate` hook are pending (`crates/mcp-host/`)
- [ ] agent: `automatron-agent` — the reasoning loop, planner adapters, BYO key, budgets, cancellation.
- [ ] model-runtime: Bundled local decision grounder over a closed candidate list; calibrated scoring and planner fallback.

## Perception and action
- [x] ui-introspection: The read-only perception pipeline: `get_ui_tree` and `find_element` over a bounded, normalized, id-addressed tree. No action verbs. [IMPLEMENTED & TESTED] (`crates/ui-introspection/`)
- [ ] ui-action: `ui.candidates` (deterministic, ≤32) and `ui.act` (node + action + revision). The only path from a decision to a mutation.
- [ ] backend-linux: AT-SPI2 `UiBackend` + `UiActionBackend`; library conversion required. [PROTOTYPE: dump binary only] (`crates/backend-linux/`)
- [ ] virtual-input: Agent-desktop pointer/keyboard (`wlr-virtual-pointer` / `zwp-virtual-keyboard`) plus uinput takeover fallback.
- [ ] desktop-session: Nested headless sway session with its own seat, curated apps, live-view frames, and explicit takeover.

## Safety and execution
- [x] fs-permission-gate: Two-tier scoped consent (General Consent + Credential Gate), path allow-listing, and the non-configurable credential-material floor. [IMPLEMENTED & TESTED, 54 tests] plus a designed **Consent v2** per-tool risk layer (`src/fs_permissions/`)
- [ ] sandbox: `bwrap` + Landlock + seccomp launcher for third-party MCP servers; manifest, fingerprint, escape suite.
- [ ] file-command-exec: Filesystem and shell primitives. [DESIGNED: no crate code yet; the pinned `harness-bash` version is invalid and must be redone]
- [ ] session-lifecycle: Process lifecycle, single instance, ordered shutdown, and the global kill switch. Emits `session_state`; the UI draws it. [REDONE: headless supervisor, no in-daemon GUI; not built]

## Product surface
- [x] mcp: stdio adapter over the MCP gateway for external clients. [V1 IMPLEMENTED: four read-only tools; gateway passthrough designed, not built]
- [ ] voice: Local STT/TTS and VAD; `voice.transcribe` / `voice.speak`; no audio leaves the host.
- [x] packaging: Signed deb/rpm repo, systemd user units, udev rule, model download, clean-VM upgrade and uninstall. [TAURI PREVIEW PIPELINE: unsigned deb, rpm, AppImage, tar.gz, and zip from `crates/desktop-ui`; the listed repo/unit/udev work is not built]
- [ ] long-term-memory: Persists agent knowledge across sessions as plain, operator-readable records and serves a token-bounded slice back. Filesystem-gated; stores and serves, never interprets, scores, or ranks.

## Pipeline sub-cards
The `ui-introspection/` stages and the platform backends are indexed in
[`modules/ui-introspection/CONTEXT.md`](../modules/ui-introspection/CONTEXT.md);
they are not repeated here.
