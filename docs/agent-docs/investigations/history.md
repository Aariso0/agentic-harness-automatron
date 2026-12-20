# Project History

A chronological record of durable project events. The source tree, tests,
manifests, and Git remain the evidence for current behaviour; this page records
what changed and why, not how the code works today.

The project previously kept working notes in a private, untracked folder. Those
notes were consolidated into this page and the relevant decision records on
2026-12-09, and the folder was removed. Dates below are the dates recorded in
the source notes (local time, UTC+05:30) unless stated otherwise.

---

## 2026-09-30 — Sensitive values in snapshots raised

[D14](../../adr/0014-untrusted-text-includes-secrets.md) was raised: a snapshot
is a durable copy of whatever was on screen, and marking content as untrusted
does not address how sensitive it is. The decision remains proposed.

---

## 2026-10-19 — Initial audit, cache, and distribution model

- An onboarding audit found three documentation/code disagreements: the
  `thiserror` version split, a stale pointer to a non-existent fixture feature,
  and a trait sketch in the decision log that predated the implemented trait.
  The implemented trait was treated as authoritative.
- The revision-stamped tree cache and its five conformance tests were added
  ([D8](../../adr/0008-revision-stamped-cache-50-ms-explicit-invalidation.md)).
  The 50 ms TTL remained an unmeasured starting point.
- The distribution model was recorded as commercial and closed source. This was
  later replaced by [D21](../../adr/0021-source-available-commercial-license-sacl-1-0.md).
- Documentation was updated to remove the "distribution model unknown" blocker
  and treat permissive-only dependency licensing as policy.

---

## 2026-10-20 — CI, encoder, errors, and the finalizer contract

- The CMake CI workflow was repaired: Qt 6 is installed per platform, and the
  test step no longer fails when no CTest tests are declared.
- A Rust CI workflow was added with `cargo test --all-targets --locked` as the
  blocking gate. Formatting and lint checks were advisory because the repository
  was not clean under either.
- The encoder was implemented and the schema document was corrected to match
  the real payload: full 16-hex content hashes in every `NodeId`, floating-point
  bounds, and a measured size of about 200 bytes per node. The generator claim
  was withdrawn until a generator exists.
- The five `NodeState` keys were fixed as always-present, superseding the older
  "selective state emission" blueprint. See
  [D24](../../adr/0024-encoder-emits-all-nodestate-keys.md).
- `IntrospectionError` moved into the shared leaf crate
  `ui-introspection-error`. See
  [D23](../../adr/0023-introspectionerror-lives-in-a-shared-leaf-crate.md).
- The finalizer module card was added to own the public entry point
  (`get_ui_tree` / `find_element`) that the stage cards did not own.

---

## 2026-10-22 — MCP stack, Linux prototype, and private notes

- The model-facing transport changed from a hand-rolled JSON-RPC server to the
  official `rmcp` Rust SDK, pinned exactly at `3.6.0`. See
  [D22](../../adr/0022-model-facing-mcp-server-uses-rmcp.md).
- The AT-SPI2 prototype was verified on Arch Linux against a live session. The
  working sequence depends on `org.a11y.Status.IsEnabled` on the session bus,
  not on the `toolkit-accessibility` setting alone. The prototype emits a
  diagnostic shape, not the product wire schema.
- Working notes, root instruction files, and the agent-facing files were kept
  untracked and ignored. The earlier attempt to track and then scrub them was
  rejected in favour of never committing them.

---

## 2026-10-23 — The ui-introspection pipeline dissolved into the harness

The separate `ui-introspection-module` repository was dissolved into this
workspace: the code, wire types, daemon transport, and MCP server became part
of the workspace, and no folder named `ui-introspection-module` remained. See
[D25](../../adr/0025-harness-absorbs-the-ui-introspection-pipeline.md).

What landed:

- A Cargo workspace rooted at the `fs-permission-gate` package with
  `members = ["crates/*"]`.
- The pipeline crates, backend seam, fixture backend, Linux prototype, shared
  wire types, MCP server, and aggregated gateway.
- A multi-client daemon that outlives its clients, with request/response ids.
- An end-to-end MCP test using a real daemon socket and a real `rmcp` client.
- The four-layer testing guide in [`testing.md`](../../development/testing.md).

Verification at the time: `cargo test --workspace --all-targets` reported 173
passed and 0 failed.

---

## 2026-10-24 — Module grouping and scoped search

- The seventeen UI-introspection cards were grouped under
  `modules/ui-introspection/`, with a folder contract.
- `find_element` gained an optional `root_id` scope across the wire type, the
  daemon, the facade, and the MCP parameter struct. A scoped query returned two
  matches in the live daemon check.
- A review of the coordinate contract confirmed that the payload carries bounds
  but no precomputed click point; the caller computes the centre.

---

## 2026-11-03 — Host/agent split and verification

- The workspace was re-verified: 173 workspace tests passed, Clippy reported no
  errors, and formatting still reported pre-existing differences.
- The Rust CI gate was found to run the root package only; `--workspace` was
  later added. The CMake CI continues to exercise only the Qt side.
- A privacy review found that the root instruction files and several documents
  pointed at private working-note paths. Those references were rewritten into
  plain project terms without rewriting Git history.
- Four product decisions were recorded:
  - [D17](../../adr/0017-the-harness-hosts-the-mcp-servers-a-separate-agent-process-reasons.md):
    the harness hosts MCP servers and a separate reasoning process is the
    client.
  - [D18](../../adr/0018-two-model-tiers-a-local-closed-candidate-grounder-and-a-byo-key-planner.md):
    a local closed-candidate grounder plus a bring-your-own-key planner.
  - [D19](../../adr/0019-linux-first-an-isolated-agent-desktop-plus-explicit-takeover-shipped-as-deb-rpm.md):
    Linux first, with an isolated desktop and explicit takeover.
  - [D20](../../adr/0020-consent-reads-run-free-every-mutation-prompts-with-its-exact-target.md):
    reads run free; every mutation prompts with its exact target.
- A phased build plan for the host, Linux backend, candidate engine, gateway,
  sandbox, reasoning process, local model, agent desktop, voice, packaging, and
  security review was written. The first gate is five stop/go spikes before
  product code.

---

## 2026-11-04 — MCP gateway connector

- `crates/mcp-host` was built: a registry and aggregated gateway exposing the
  enabled servers behind one socket. The live proof listed the four UI tools,
  routed `get_ui_tree` through the gateway, returned a typed error for an
  unknown tool, detected a second daemon on the same socket, replaced a stale
  socket left by a killed daemon, and removed both sockets on `SIGINT`.
- The gateway used an allow-list policy for the four read-only tools. The
  filesystem permission gate was not yet mounted behind the policy hook.
- `ServerHandle::Child`, health checks, restart/quarantine, and the tool-event
  feed into the UI were deliberately left unbuilt because the dependencies or
  server crates did not exist.
- The root instruction files were recorded as byte-identical twins.
- Publishing policy for instruction files was fixed: only the repository-root
  instruction files stay private; an instruction file inside a subfolder is
  ordinary project documentation. This does not change the rule that working
  notes stay out of the public tree.

---

## 2026-11-05 — File and command execution contract

A review of the file-command-execution card found that the card's output line
placed a permission error inside the success payload, which contradicts D7. The
recommended contract was:

- `PermissionDecision` stays the shipped input type; a `Granted` value must not
  be accepted from a caller because it authorises nothing in particular.
- `ExecutionResult` should carry `status`, capped `stdout` and `stderr`,
  `exit_code: Option<i32>`, `duration_ms`, `truncated`, and `spill_path`.
- A refused permission and a failed spawn are typed errors. A non-zero exit and
  a timeout are results, not errors.
- Truncation must never be silent: `truncated` implies a readable spill file.
- The shell path needs either a tool-level permission check or a gateway policy
  hook; a path check cannot authorise an arbitrary command line.

The advice was recorded, not implemented.

---

## 2026-12-09 — Source-available licence and documentation consolidation

- The project relicensed under the Automatron Source-Available Commercial
  License 1.0 (`LicenseRef-SACL-1.0`). See
  [D21](../../adr/0021-source-available-commercial-license-sacl-1-0.md).
- `THIRD_PARTY_LICENSES/` was added with per-crate notices for 182 resolved
  Rust crates, the Python dependencies, and the Qt 6 option. Recorded exceptions
  are MPL-2.0 for `option-ext` and the LGPL-3.0/GPL-3.0/commercial choice for
  Qt.
- Documentation was rebuilt around this directory: the monolithic decision log
  was split into numbered records, the stack list was consolidated in
  [`technology-stack.md`](../../architecture/technology-stack.md), and the private working notes were summarized here and
  removed.

---

## 2026-12-10 — VERSION-driven Linux release

- The root `VERSION` file became the single release version. See
  [D31](../../adr/0031-version-file-drives-releases.md).
- `.github/workflows/release.yml` builds an unsigned Linux release from that
  value: AppImage, tar.gz, zip, deb, rpm, and Flatpak. See
  [D32](../../adr/0032-0-1-0-ships-unsigned-linux-previews-including-flatpak.md)
  and [`release.md`](../../operations/release.md).
- The CMake CI matrix was reduced to Linux; the macOS and Windows jobs had no
  built, tested target behind them.
- Dependabot version updates were configured for the Cargo workspace, the
  Python input bridge, and GitHub Actions. See
  [D30](../../adr/0030-dependabot-manages-dependency-updates.md).

---

## 2026-12-10 — release metadata moved to release.toml

- The root `VERSION` file became `release.toml`, holding `[release] name` and
  `[release] version`. See
  [D33](../../adr/0033-release-metadata-lives-in-release-toml.md), which
  supersedes [D31](../../adr/0031-version-file-drives-releases.md).
- `scripts/release-metadata.sh` reads the fields, `scripts/sync-version.sh`
  stamps the version, and `cmake/ReleaseMetadata.cmake` supplies it to both
  CMake builds.
- The release workflow triggers on `release.toml`, and the name now supplies
  artifact filenames and the release title.

---

## 2026-12-10 — releases wait for CI

- The Rust CI and CMake CI workflows became reusable (`workflow_call`), and the
  release workflow calls both before its release job starts. See
  [D34](../../adr/0034-releases-run-the-ci-workflows-first.md).
- The called workflows now use concurrency groups that combine the caller and
  the workflow name (`${{ github.workflow }}-rust-<ref>` and
  `${{ github.workflow }}-cmake-<ref>`), because a called workflow sees the
  caller's name in `${{ github.workflow }}`. This keeps the two calls apart and
  keeps a standalone CI run on the same push from cancelling the release's
  copy.
- The first 0.1.0 release run failed while building the Flatpak because
  `flatpak-builder` calls `eu-strip`, which the runner lacked. The release
  workflow now installs `elfutils`; `tests/release_automation.rs` guards the
  dependency.
- The next attempt failed because a relative Flatpak `command` is looked up
  under `/app/bin`. The manifest now uses `/app/automatron/AppRun`. See
  [D35](../../adr/0035-the-flatpak-runs-the-copied-appdir-apprun.md).
- The attempt after that got through the build and failed in `flatpak
  build-export`: the runner's icon validator cannot read SVG. The Flatpak now
  installs the AppDir's rendered PNG and leaves the SVG out of `share/icons`.
  See [D36](../../adr/0036-the-flatpak-exports-the-rendered-png-icon.md).
- The next run passed the CI gate, built all six artifacts, and published
  `v0.1.0` at `a76102f`.

---

## 2026-12-11 — Owner-gated merges and documentation alignment

- Merges to `main` now require one approving review from the repository owner,
  through `.github/CODEOWNERS` plus the `main-approval` ruleset. The owner keeps
  an admin-role bypass in `pull_request` mode so they can merge their own pull
  requests. See
  [D37](../../adr/0037-main-merges-require-the-owners-approval.md).
- A live test repository showed that a required review count of zero disables
  code-owner enforcement; the ruleset uses a count of one.
- `tests/repository_governance.rs` guards the CODEOWNERS rule the ruleset
  depends on.
- The root `README.md` and `PLAN.md` were rewritten against
  [`status.md`](../../status.md), [`requirements.md`](../../requirements.md), and the module
  cards. The old drafts described `ui/`, `Voice-AI`, and the build as future work
  that no longer matched the tree.

---

## 2026-12-14 — The palette stays usable, and takes a provider key

- The palette stopped hiding itself on focus loss and became 96% opaque with no
  `backdrop-filter`; the footer is pinned to the bottom of the window. On the
  Linux target a compositor can move focus to a tray menu, and a window cannot
  blur the desktop behind it, so the Raycast dismissal and frost patterns were
  unusable. See
  [D42](../../adr/0042-the-palette-stays-open-on-focus-loss-and-is-opaque-without-window-blur.md).
- A settings pane now takes an OpenAI, Anthropic, OpenRouter, or OpenAI-compatible
  provider, a model, an optional base URL, and a key. Settings are stored through
  the `keyring` crate at the `automatron` / `planner` coordinates the planner card
  already names; the `secret-tool` subprocess prototype was removed. Without a
  keyring the settings are session-only and the pane says so. OpenAI-compatible
  may omit the key for local no-auth endpoints but requires a base URL and model.
- With a key saved, a prompt is one provider HTTP call from the UI process. The
  palette turns blue while waiting, then shows the reply or a redacted typed
  error and restores the previous status. The harness still never sees the key.
  See
  [D43](../../adr/0043-the-desktop-ui-holds-the-provider-key-in-the-keyring-and-calls-the-provider.md).
- R25.4 was rewritten to require the keyring and forbid every other sink.
  R25.6 and R25.7 add the provider reply and typed-error restore.
- `scripts/states.sh` captures red Idle, blue Working, and grey Stopped/Offline
  in headless Chrome and asserts the painted dot pixel, so the four states can be
  reviewed by a bot from screenshots instead of by eye. `docs/development/testing.md` has the
  prompt to give the reviewer.
- `scripts/check-tree.sh` now prunes `target/`: the new TLS dependency vendors
  `.h` files under `crates/desktop-ui/target`, and the retired-source scan was
  treating build output as source.

---

## 2026-12-18 — Resizable palette, conversation history, and Markdown replies

- The palette window is resizable with a 420×320 minimum and eight edge/corner
  handles calling Tauri's `startResizeDragging`; the panel fills the window and
  the workspace scrolls. See
  [D44](../../adr/0044-the-palette-resizes-and-keeps-local-history-and-markdown.md).
- Prompts and replies are kept in a capped conversation history persisted in the
  webview's `localStorage`, restored on boot, and rendered as cards above the
  current answer.
- Assistant replies render a Markdown subset through a DOM-only parser and
  builder without `innerHTML`; `http(s)` links open through `xdg-open` via a
  validated Tauri command instead of navigating the palette webview.
- Provider HTTP calls are covered against a local mock OpenAI-compatible server
  for keyless and bearer-key endpoints, including redacted HTTP errors.
- The layout has a Claude-style sessions sidebar and bottom composer. Sessions
  are created, switched, deleted, and persisted in `localStorage` under
  `automatron.sessions.v1`; legacy `automatron.chat-history.v1` data migrates
  into the first session. See
  [D45](../../adr/0045-the-palette-adds-a-sessions-sidebar-and-bottom-composer.md).

---

## 2026-12-19 — Error notices expire and sessions survive a restart

- Errors no longer live in renderer state. A failed action shows a floating
  notice above the composer for 0.5 s and then clears it, so a fixed error
  cannot reappear on the next render.
- Boot restores stored sessions before `ready`, `ready` preserves the restored
  sessions and active id, and the store is saved after boot and on `pagehide`.
  A restart opens the previously active chat instead of adding a new empty one.
  See
  [D46](../../adr/0046-errors-expire-and-the-active-session-survives-launch.md).
- The consent test password is generated at runtime instead of using a string
  literal, clearing the CodeQL hard-coded-password alert in
  `crates/desktop-ui/src/consent.rs`.
- Merged `main` (including the website integration) and updated the website FAQ
  and integration summary so the retired-UI tree scan stays green.

---

## Verification baseline

These are the last recorded full-suite results, from 2026-11-03 unless stated
otherwise. They are historical evidence, not a promise about the current tree.

| Check | Result |
|---|---|
| `cargo test --workspace --all-targets` | 173 passed, 0 failed |
| `cargo test --all-targets --locked` (root package only) | 69 passed, 0 failed |
| `cargo clippy --workspace --all-targets` | No errors; warn-level lints in tests and the Linux prototype |
| `cargo fmt --all -- --check` | Failed; 86 hunks in 11 files, mostly pre-existing |
| `cargo test --workspace --all-targets --locked` after the gateway work | 32 test binaries, all green |
| `cargo test --workspace --all-targets --locked` on 2026-12-10 | 193 passed, 0 failed |
| `cargo test --workspace --all-targets --locked` on 2026-12-11 | 194 passed, 0 failed |
| `cargo test --workspace --all-targets --locked` on 2026-12-18 | 193 passed, 0 failed |
| `sh crates/desktop-ui/scripts/test.sh` on 2026-12-19 | 62 unit passed (1 ignored), 4 integration passed, 35 renderer passed; fmt, clippy, tree check green |
| `cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release` on 2026-12-10 | Built `Voice-AI` and compiled in `0.1.0` |
| Live MCP end-to-end test | Real daemon socket and real `rmcp` client passed |

---

## Earlier findings and their outcome

| Finding | Outcome |
|---|---|
| `thiserror` 1.0 versus 2.0 between manifests | Direct dependency held at `1.0.x`; `rmcp` pulls `2.0.21` transitively. Both coexist by design. |
| Trait sketch in the decision log did not match the implemented trait | The implemented trait is authoritative; the sketch was historical. |
| Pointer to a fixture feature that did not exist | The fixture is a separate crate; the pointer was stale. |
| `long-term-memory` described as unbuilt while code existed | Corrected in the module card and index on 2026-12-09. The code and tests exist. |
| `atspi` recorded as unpinned while the manifest pinned it | The manifest has `=0.30.0`; the audit text was corrected on 2026-12-09. |
| Tests appended to the real audit log | Recorded as a known side effect; test runs can pollute `audit/audit.log`. |
| CMake test step failed with no tests declared | Workflow now uses `--no-tests=ignore`. |
| Rust CI ran the root package only | `rust.yml` now passes `--workspace`. |
| Private working-note paths appeared in public documents | Rewritten in plain project terms; earlier commits still contain them, and no history rewrite was performed. |

---

## Open work at consolidation

The following are open. They are tracked in
[`status.md`](../../status.md) as well.

1. Implement `UiBackend` for `crates/backend-linux` and make it selectable.
2. Write the remaining conformance tests: R2, R3, R4, R7–R10, R12, R13,
   R15–R18.
3. Give `session-lifecycle` an explicit `start_session` and shutdown primitive.
4. Fix the `InvalidQuery` rendering so it shows a plain span instead of a Rust
   `Debug` value.
5. Mount the filesystem permission gate behind the gateway's policy hook.
6. Mount the gateway's UI server on the in-process tree to remove the extra IPC
   hop.
7. Attach the tool-event feed to the UI.
8. Decide the shell authorization path and the denial-to-error-code mapping.
9. Build the file, shell, memory, voice, and system-utility servers.
