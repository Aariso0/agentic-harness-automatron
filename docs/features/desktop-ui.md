# Desktop UI

`automatron-ui` is the operator surface of the harness: a Claude
Desktop–style chat workspace that shows the agent state, manages local
sessions, takes prompts, answers consent requests, and carries the emergency
stop. It replaces the retired desktop client and is built clean-room under
`crates/desktop-ui`; the old tree is not a source.

The crate is a Rust and Tauri application. The window is a plain HTML, CSS, and
ES-module webview with no Node build step, bundler, or npm dependency. Node's
built-in test runner executes the renderer tests only. Versions are in
[`technology-stack.md`](../architecture/technology-stack.md).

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

The window opens at 680×520 px, is resizable down to 420×320 px, and is
frameless, transparent, always on top, centred, and hidden at launch. Because
the window has no decorations, eight edge and corner handles call Tauri's
`startResizeDragging` (permission `core:window:allow-start-resize-dragging`) so
the operator can drag any side or corner. It has no taskbar entry. Close and
Escape hide it; losing focus does not, because a Wayland compositor or a tray
menu can take focus mid-interaction. The tray is the way back. Quit is the only
exit.

The panel is 96% opaque and does not use a backdrop blur. A Linux window cannot
blur the desktop behind it, so a frosted panel would let every bright window show
through. The layout has a dark sessions sidebar (brand, `New chat`, `Recents`,
Stop/Resume, Settings) and a main conversation pane with a top bar, a centrally
aligned scrollable conversation/empty state, and a rounded bottom composer. The
sidebar can collapse behind the top-bar toggle. The palette fills the window and
the workspace is the vertical scroll container, which keeps the composer at the
bottom while a long conversation scrolls inside the panel.
[D42](../adr/0042-the-palette-stays-open-on-focus-loss-and-is-opaque-without-window-blur.md)
records why the palette stays open and opaque;
[D44](../adr/0044-the-palette-resizes-and-keeps-local-history-and-markdown.md)
records the resize handles, local history, and Markdown rendering;
[D45](../adr/0045-the-palette-adds-a-sessions-sidebar-and-bottom-composer.md)
records the sessions model, migration, and Claude-style layout.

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
never uses the idle red brand. A provider request reuses the Working blue while
it waits, then returns to the previous status. The tray uses the same mapping:
the red and blue logos are embedded from `assets/`, the grey variant is a neutral
tint of the red logo, and the tooltip carries the label plus the latest detail.

The renderer receives `harness://status` with `{state, label, detail, tone}` and
`harness://control` with `{stopped, connected}`. Consent requests arrive on
`harness://consent`; every other daemon message arrives on `harness://event`.

---

## Wire contract

The client speaks the daemon envelope in [`protocol.md`](../api/protocol.md) §1. It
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

- **Prompt.** Enter on the bottom-composer prompt sends a non-empty message;
  Shift+Enter inserts a newline. The textarea auto-grows up to 140 px.
- **Sessions.** The sidebar lists sessions newest-first with a title derived
  from the first user prompt (truncated to 48 characters, `New chat` when
  empty). `New chat` creates and selects an empty session (reusing an already
  empty active session); clicking a session switches to its conversation;
  hovering a row reveals a delete control. Deleting the active session selects
  another or starts a fresh empty session; the last session is never lost. At
  most 50 sessions are kept and each session's history keeps the newest 200
  entries. Switching, creating, or deleting a session clears transient
  streamed answer/activity rows and completion state; consent cards stay
  global. Session controls are disabled while a provider request is in flight.
  Sessions persist in the webview's `localStorage` under
  `automatron.sessions.v1`, restored and sanitized on boot. If no sessions
  store exists but the legacy `automatron.chat-history.v1` history does, that
  history migrates into one session. The sidebar collapse preference persists
  under `automatron.sidebar-collapsed.v1`. Boot restores the stored sessions
  before the daemon `ready` payload is applied, and `ready` preserves the
  restored sessions and active id, so a restart opens the chat that was active
  before the restart rather than adding another empty chat. The restored (or
  initial) sessions are saved again after boot and on `pagehide`.
- **Errors.** A failed action shows a floating notice above the composer for
  0.5 s, then it hides and clears itself. The notice is not part of the
  persistent renderer model, so a re-render cannot bring a fixed error back; a
  later success clears it immediately. [D46](../adr/0046-errors-expire-and-the-active-session-survives-launch.md)
  records the expiry and restore behavior.
- **Answer and history.** Chunks accumulate into one answer. The prompt and reply
  are appended to the active session's conversation history. The workspace is
  the scroll container and follows new history or streamed answer text; a long
  conversation stays scrollable inside the panel. Sessions are client-side only
  and are never sent to the daemon or model context. Tool events append one
  activity row each. The activity list keeps arrival order and caps at 200
  rows.
- **Markdown.** Assistant replies render a Markdown subset: headings,
  paragraphs, fenced code blocks, inline code, bold, italics, bullet and ordered
  lists, blockquotes, horizontal rules, and `http(s)` links. The parser returns
  tokens and the renderer creates DOM nodes with `createElement`, `textContent`,
  and `createTextNode`, never `innerHTML`; raw HTML stays text and non-`http(s)`
  links stay text. Clicking an `http(s)` link invokes `open_external_url`, which
  accepts only `http`/`https` URLs with a host and launches `xdg-open`, so the
  webview never navigates away from the palette.
- **Consent.** Each pending request renders a card above the input. Tier 1 can
  approve immediately; Tier 2 requires a non-empty password. Escape is not a
  decision; it only hides. A decision for an unknown request is not sent.
- **Stop and Resume.** The sidebar footer and the tray menu both expose them.
  The tray enables Stop only while connected and not stopped, and Resume only
  while stopped.
- **Keyboard.** Tab and Shift+Tab cycle focus inside the palette. Escape hides.

All daemon and model text is inserted as text nodes or with `textContent`,
never `innerHTML`.

---

## LLM settings

The gear button opens a settings pane inside the palette. It carries provider
(OpenAI, Anthropic, OpenRouter, OpenAI-compatible), model, API key, and (for
OpenAI-compatible) a Base URL, plus Save, Clear, and a one-line status. The model
field falls back to the provider default when blank, except OpenAI-compatible
where the model is required.

The settings live in the OS keyring, not in a file the UI owns. The entry is
`automatron` / `planner`, the same coordinates `modules/agent.md` specifies, and
its value is a JSON blob with the provider, model, key, and base URL. The Secret
Service (GNOME Keyring, KWallet, or KeePassXC with its Secret Service bridge)
encrypts it at rest and owns the unlock policy. If no keyring is available the
settings are held in memory for the session only, and the pane says so instead of
claiming a save. Clear deletes the keyring entry and returns the UI to local
demo mode. The view passed to the renderer (`LlmSettingsView`) carries
`has_key`/`configured`/`persisted` and never the key itself, so no key can reach
the webview, an event payload, or a log line. [D43](../adr/0043-the-desktop-ui-holds-the-provider-key-in-the-keyring-and-calls-the-provider.md)
records why the UI process owns this rather than the harness.

With a configured provider, Enter on a prompt is a provider request instead of
the daemon demo. OpenAI, Anthropic, and OpenRouter require a key. OpenAI-compatible
requires a base URL and model and may omit the key for local no-auth endpoints; in
that case the UI posts to `<base_url>/chat/completions` (or uses the URL as-is
when it already ends with `/chat/completions`) without an Authorization header.
The palette turns blue while the call is in flight, then shows the reply and
returns to the previous status. A provider failure is shown as text with the same
restore; a 401, a timeout, a non-JSON body, and an empty reply all arrive as
messages, never as a silent empty answer. The key, when present, is sent only on
that request, and error text is redacted against the key before it reaches the UI.

The harness and the daemon never see the key or the provider call. That keeps
the trust boundary in `modules/agent.md` intact while the agent crate does not
exist yet; when it lands, the planner call moves into the agent process and the
UI becomes a settings surface over the same keyring entry.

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
| `src/app_state.rs` | Shared model, fan-out, Tauri commands including the external-link opener |
| `src/llm.rs` | Providers, keyring bridge, request builders, reply parsing, redaction |
| `src/web.rs` | Embedded assets and webview payload types |
| `web/` | Palette markup, styles, renderer model, IPC wiring, font |
| `tests/` | Socket round trip and endpoint/spawn contracts |
| `scripts/test.sh` | Rust + Node + format + lint + tree check |
| `scripts/check-tree.sh` | Fails on retired UI references or sources |
| `scripts/capture.sh` | Builds, toggles the palette, and takes a screenshot |
| `scripts/states.sh` | Captures the four visual states in headless Chrome |
| `scripts/states.mjs` | Drives Chrome over CDP and reads computed styles |
| `scripts/states_check.py` | Asserts tone, label, painted dot pixel, and no scroll |

---

## Run and test

A fresh clone needs the webview and tray libraries before the palette can
build: `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`,
`librsvg2-dev`, `libgtk-3-dev`, `libxdo-dev`, and `libssl-dev` on
Debian/Ubuntu, plus `build-essential` and `pkg-config`. Versions are in
[`technology-stack.md`](../architecture/technology-stack.md).

Build the harness first:

```sh
cargo build --bin automatron-harness
```

Then run the daemon and the palette in two terminals:

```sh
# terminal 1
./target/debug/automatron-harness \
  --pipe-name /tmp/automatron-harness.sock \
  --ui-backend fixture

# terminal 2
cd crates/desktop-ui
cargo run -- --no-spawn --socket /tmp/automatron-harness.sock
```

The UI spawns a harness only when one sits beside its own binary
(`crates/desktop-ui/target/debug/automatron-harness`), which a fresh clone does
not produce. It finds a live harness through `--socket`,
`AUTOMATRON_HARNESS_SOCKET`, `$XDG_RUNTIME_DIR/automatron/ui.sock`, or the
default `/tmp/automatron-harness.sock`; with none live and no sibling binary, the
palette opens Offline. `--no-spawn` with the explicit socket is the reliable
fresh-clone path. `--toggle` shows or hides a running instance, and the tray is
the summon path on Wayland.

The crate's full gate:

```sh
sh crates/desktop-ui/scripts/test.sh
```

That runs `cargo test --locked --all-targets`, `node --test web/render.test.mjs`,
`cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`,
and `scripts/check-tree.sh`. The repository-level test command adds the root
workspace suite; see [`testing.md`](../development/testing.md).

`scripts/capture.sh [output.png]` builds the palette, toggles it, and captures
the screen with `grim` (Wayland) or `gnome-screenshot` (X11). It is a manual
visual check, not part of the gate.

`scripts/states.sh` runs headless Chrome against the renderer with a mock Tauri
bridge and checks red Idle, blue Working, grey Stopped, and grey Offline from the
painted pixels; see [`testing.md`](../development/testing.md) for the report and the reviewer
prompt.

---

## Limits

- Linux x86_64 is the shipped target. The crate currently uses Unix sockets and a
  Linux tray directly.
- The global hotkey is X11-only. Wayland relies on the tray and `--toggle`.
- Sessions are stored in the webview's local storage on this machine and
  profile only. They are not synced across machines or users, and clearing
  webview data clears them. The palette does not play audio, show
  notifications, or render the agent desktop.
- Saved provider settings need a running Secret Service collection; without one
  they last for the session and the pane says so. The keyring holds the settings,
  so the UI process no longer needs them in a config file.
- The provider call runs from the UI process and is billed to the operator's
  provider account (or to a local compatible endpoint). It is sent only while a
  provider is configured and a prompt is submitted.
- Tray availability depends on a StatusNotifier/AppIndicator host. Without one
  the palette still runs, but summoning is limited to launching the binary again
  or `--toggle`.
- The decision records are [D38](../adr/0038-the-desktop-client-is-a-clean-room-tauri-palette.md),
  [D39](../adr/0039-the-desktop-ui-is-its-own-cargo-workspace.md),
  decision record 0040,
  [D43](../adr/0043-the-desktop-ui-holds-the-provider-key-in-the-keyring-and-calls-the-provider.md),
  [D44](../adr/0044-the-palette-resizes-and-keeps-local-history-and-markdown.md),
  [D45](../adr/0045-the-palette-adds-a-sessions-sidebar-and-bottom-composer.md),
  and
  [D46](../adr/0046-errors-expire-and-the-active-session-survives-launch.md).
