# Desktop UI

`automatron-ui` is the operator surface of the harness: a Raycast-style palette
that shows the agent state, takes prompts, answers consent requests, and carries
the emergency stop. It replaces the retired desktop client and is built
clean-room under `crates/desktop-ui`; the old tree is not a source.

The crate is a Rust and Tauri application. The window is a plain HTML, CSS, and
ES-module webview with no Node build step, bundler, or npm dependency. Node's
built-in test runner executes the renderer tests only. Versions are in
[`stack.md`](stack.md).

---

## Shape

```
webview (web/)                     Rust process                        daemon
┌──────────────────┐   commands   ┌──────────────────────────┐        ┌────────────────────┐
│ palette renderer │ ───────────► │ app_state                 │  UDS   │ automatron-harness │
│ status, answer,  │              │ status / consents / tray  │ ─────► │ state + consent    │
│ activity, consent│ ◄─────────── │ client                    │ ◄───── │ events             │
└──────────────────┘   events     └──────────────────────────┘        └────────────────────┘
                                         │
                                         ├── tray icon and menu (always present)
                                         └── spawns the sibling harness when nothing is live
```

The window is 680 px wide, content-driven up to 520 px, frameless, transparent,
always on top, centred, and hidden at launch. It has no taskbar entry. Close,
Escape, and losing focus hide it; the tray is the way back. Quit is the only exit.

---

## States

Every daemon state maps to exactly one visual status. The status chooses the
brand tone, the ambient tint, the tray icon, and the header label.

| Daemon state | Visual state | Tone | Label |
|---|---|---|---|
| `Idle` | `Idle` | red | Idle |
| `Thinking`, `Executing`, `Listening` | `Working` | blue | Working |
| `Terminated` | `Stopped` | grey | Stopped |
| no live connection | `Offline` | grey | Harness offline |
| anything else | `Unknown` | grey | Unknown |

Red means the agent is idle and can accept a prompt. Blue means it is working.
Grey means stopped, offline, errored, or unknown. Grey is never labelled Idle and
never uses the idle red brand. The tray uses the same mapping: the red and blue
logos are embedded from `assets/`, the grey variant is a neutral tint of the red
logo, and the tooltip carries the label plus the latest detail.

The renderer receives `harness://status` with `{state, label, detail, tone}` and
`harness://control` with `{stopped, connected}`. Consent requests arrive on
`harness://consent`; every other daemon message arrives on `harness://event`.

---

## Wire contract

The client speaks the daemon envelope in [`protocol.md`](protocol.md) §1. It
decodes `state_change`, `response_chunk`, `response_complete`, `transcript`,
`tool_event`, `consent_request`, `error`, `session_terminated`, and `pong`; an
unknown `type` is ignored and a malformed line is reported locally and skipped.

The envelope is the one in `src/ipc/protocol.rs`. `state_change` carries `state`;
`tool_event` carries `event_kind` (`started`, `completed`, `failed`), `tool_name`,
`args`, `risk_level` (`low`, `medium`, `high`), and optional `output` and `error`;
`consent_request` carries `id`, `path`, `operation`, `reason`, `is_high_risk`,
`requires_password`, and `tier` (1 general consent, 2 credential gate).
Outbound lines are exactly one JSON object per `\n`:

| Action | Line |
|---|---|
| prompt | `{"type":"prompt_submit","text":"..."}` |
| consent | `{"type":"consent_response","request_id":"...","approved":true,"scope_expansion":"once","password_provided":"...","operator_notes":null}` |
| kill | `{"type":"kill"}` |
| resume | `{"type":"resume"}` |
| ping | `{"type":"ping"}` |

A denial is `approved:false` with `password_provided:null`. Scope is `once`,
`session`, or `persistent` under the `scope_expansion` key. The Tier 2 password
is held in the consent draft, sent once, and cleared immediately; it is never
logged or written to disk. Stop takes effect in
the UI at once: the palette shows grey Stopped, ignores late chunks and tool
events, and refuses prompts until Resume.

---

## Endpoints and spawn

Resolution order, first match wins:

1. `--socket <path>`
2. `AUTOMATRON_HARNESS_SOCKET`
3. `$XDG_RUNTIME_DIR/automatron/ui.sock`
4. `/tmp/automatron-harness.sock`

With `--socket` there is no fallback. With no override, the first candidate that
accepts a connection wins. If none is live and spawning is enabled, the UI starts
`automatron-harness` from its own directory with `--pipe-name <resolved socket>`
and working directory `$XDG_DATA_HOME/automatron` (falling back to
`$HOME/.local/share/automatron`). Before spawning it creates `audit/`, `memory/`,
and `config/`, and seeds `config/permissions.json` from the packaged baseline only
when the destination is absent. `--no-spawn` disables both the spawn and the seed.

A missing sibling binary or a failed spawn leaves the palette usable with grey
`Harness offline`; it never panics. The client reconnects with a bounded backoff
of 250 ms to 5 s.

---

## Operator flow

- **Prompt.** Enter sends a non-empty prompt; Shift+Enter inserts a newline.
- **Answer.** Chunks accumulate into one answer. Tool events append one activity
  row each. The activity list keeps arrival order and caps at 200 rows.
- **Consent.** Each pending request renders a card above the input. Tier 1 can
  approve immediately; Tier 2 requires a non-empty password. Escape is not a
  decision; it only hides. A decision for an unknown request is not sent.
- **Stop and Resume.** The keycap footer and the tray menu both expose them. The
  tray enables Stop only while connected and not stopped, and Resume only while
  stopped.
- **Keyboard.** Tab and Shift+Tab cycle focus inside the palette. Escape hides.

All daemon text is inserted with `textContent`, never `innerHTML`.

---

## Summoning and tray

The tray is the guaranteed summon path, plus an X11-only best-effort
`Alt+Space`. The global shortcut registers only when `DISPLAY` is set and
`WAYLAND_DISPLAY` is absent, so a Wayland session uses the tray or
`automatron-ui --toggle`. `--toggle` reaches an already running instance through
the single-instance plugin and exits 0.

The tray menu has Open, Stop agent, Resume agent, and Quit. If tray creation
fails, the app logs the failure and continues with the palette; a desktop without
a tray is not a crash.

---

## Files

| Path | Purpose |
|---|---|
| `Cargo.toml`, `Cargo.lock` | The crate's own workspace and dependency lock |
| `build.rs` | `tauri-build` entry point |
| `tauri.conf.json` | Window, webview assets, CSP, bundle targets and Linux payload |
| `capabilities/default.json` | Webview permission set |
| `icons/` | Bundle icons derived from the red logo |
| `src/main.rs` | CLI, endpoint resolution, single instance, Tauri builder, window events |
| `src/lib.rs` | Module re-exports only |
| `src/status.rs` | Daemon state to `VisualState` and `Tone` |
| `src/protocol.rs` | Harness events, consent payloads, `UiCommand` encoding |
| `src/endpoint.rs` | Candidate list, resolution, data directory, seed, spawn spec |
| `src/client.rs` | Background Unix socket client, reconnect, event stream |
| `src/daemon.rs` | Directory preparation and process spawn |
| `src/consent.rs` | Consent drafts, password gating, response construction |
| `src/lifecycle.rs` | Lifecycle commands, visibility transitions, tray enablement |
| `src/brand.rs` | PNG decode, background removal, crop, resize, tint, tooltip |
| `src/tray.rs` | Tray icon and menu wiring |
| `src/app_state.rs` | Shared model, fan-out, Tauri commands |
| `src/web.rs` | Embedded assets and webview payload types |
| `web/` | Palette markup, styles, renderer model, IPC wiring, font |
| `tests/` | Socket round trip and endpoint/spawn contracts |
| `scripts/test.sh` | Rust + Node + format + lint + tree check |
| `scripts/check-tree.sh` | Fails on retired UI references or sources |
| `scripts/capture.sh` | Builds, toggles the palette, and takes a screenshot |

---

## Run and test

Build the harness first if the UI should spawn it:

```sh
cargo build --bin automatron-harness
cd crates/desktop-ui
cargo run
```

Use `cargo run -- --no-spawn --socket /tmp/automatron-harness.sock` to attach to a
harness you started yourself. `--toggle` shows or hides the running instance.

The crate's full gate:

```sh
sh crates/desktop-ui/scripts/test.sh
```

That runs `cargo test --locked --all-targets`, `node --test web/render.test.mjs`,
`cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`,
and `scripts/check-tree.sh`. The repository-level test command adds the root
workspace suite; see [`testing.md`](testing.md).

`scripts/capture.sh [output.png]` builds the palette, toggles it, and captures
the screen with `grim` (Wayland) or `gnome-screenshot` (X11). It is a manual
visual check, not part of the gate.

---

## Limits

- Linux x86_64 is the shipped target. The crate currently uses Unix sockets and a
  Linux tray directly.
- The global hotkey is X11-only. Wayland relies on the tray and `--toggle`.
- The palette does not persist conversations, play audio, show notifications, or
  render the agent desktop.
- Tray availability depends on a StatusNotifier/AppIndicator host. Without one
  the palette still runs, but summoning is limited to launching the binary again
  or `--toggle`.
- The decision records are [D38](decisions/0038-the-desktop-client-is-a-clean-room-tauri-palette.md),
  [D39](decisions/0039-the-desktop-ui-is-its-own-cargo-workspace.md), and
  decision record 0040.
