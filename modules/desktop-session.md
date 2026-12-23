---
module: desktop-session
status: drafted
consumes: [input-action-result, ui-state-snapshot]
produces: [agent-desktop, view-frame, session-state]
last-updated: 2026-11-03
---

# What it does
Gives the agent its **own desktop**: a nested headless compositor with its own
seat, pointer, focus, and launched applications, so it can browse and type while
the user keeps using the machine. It also owns explicit **takeover** — acting on
the user's seat when the task names a window there — and streams a live view of
the agent desktop to the desktop UI.

# In Use
- [sway](https://swaywm.org/) — headless compositor (`WLR_BACKENDS=headless`,
  one headless output, `WLR_LIBINPUT_NO_DEVICES=1`). MIT.
- [wlroots](https://gitlab.freedesktop.org/wlroots/wlroots) — the protocols sway
  exposes: `wlr-virtual-pointer`, `zwp-virtual-keyboard`, `wlr-screencopy`. MIT.
- [wayland-client](https://crates.io/crates/wayland-client) — bind the nested
  session's protocols from the harness. 0.31.15, MIT.
- [wayland-protocols-wlr](https://crates.io/crates/wayland-protocols-wlr) —
  generated bindings for the three wlroots protocols. 0.3.12, MIT.
- [grim](https://sr.ht/~emersion/grim/) — frame capture in v1. A small,
  auditable CLI at 2-5 fps; replaced by an in-process screencopy client when the
  frame loop needs sub-200 ms latency. MIT.
- [evdev](https://crates.io/crates/evdev) — uinput absolute tablet for takeover
  only (`evdev::uinput::VirtualDevice`). 0.13.2, `Apache-2.0 OR MIT`.
- [tokio](https://tokio.rs/) — session supervision, capture loop, teardown.
- [serde](https://serde.rs/) — session and frame headers for the media channel.

### License audit
Checked 2026-11-03 against crates.io and the upstream projects.

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| sway | `MIT` | Allowed | MIT only. | None |
| wlroots | `MIT` | Allowed | MIT only. | None |
| wayland-client 0.31.15 | `MIT` | Allowed | MIT only. | None |
| wayland-protocols-wlr 0.3.12 | `MIT` | Allowed | MIT only. | None |
| grim | `MIT` | Allowed | MIT only. | None |
| evdev 0.13.2 | `Apache-2.0 OR MIT` | Allowed | Elect MIT. | None |

`uinput` (the WTFPL crate) was rejected: the licence is permissive but it is not
on the project's allow-list, and `evdev` covers the same interface.

# Excluded
- **A literal logind seat.** A second seat needs a second DRM device; a laptop
  does not have one. The nested compositor gives the same isolation without it.
- **uinput in agent mode.** The agent's pointer is the nested session's pointer.
  Injecting into the host seat while the user types is the failure this module
  exists to prevent.
- **Cross-session control.** The agent cannot click a window in the user's seat
  from the agent desktop. "Do X in this window" switches to takeover, explicitly.
- **Confinement-first app-store formats.** Neither can manage a nested seat,
  run user units, or reach `/dev/uinput` under strict confinement.
- **DRM, games, and portals.** A nested session sees no real GPU device and no
  portal-mediated camera or screen share. Curated apps only.
- **X11 takeover as the default path.** XTest works on X11 sessions but not on
  Wayland; AT-SPI actions first, uinput second, for both.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| Compositor | `sway` with a headless output | distro package | wlroots-native virtual input and screencopy; no custom compositor to maintain. |
| Session input | `wlr-virtual-pointer` + `zwp-virtual-keyboard` | protocol versions pinned at build | Scoped to the nested seat; the host pointer never moves. |
| Capture | `grim` over `wlr-screencopy` | distro package | 2-5 fps JPEG/PNG in v1; a direct client is the follow-up when the frame loop must be faster. |
| Takeover | AT-SPI actions, then `evdev` uinput tablet | `=0.13.2` | Native action where offered; absolute pointer only as fallback. |
| Runtime | `tokio` | 1.54.1 | Supervision, backpressure, teardown deadlines. |
| Media | Separate Unix socket, length-prefixed frames | — | Control and consent never share this socket. |

# File & Folder Layout
```
crates/desktop-session/
  Cargo.toml
  src/lib.rs        ← SessionManager: start(mode), stop(id), list()
  src/session.rs    ← sway spawn, env, socket paths, health, teardown
  src/launch.rs     ← curated app launcher (browser, files, terminal, editor)
  src/input.rs      ← virtual pointer / virtual keyboard bindings
  src/capture.rs    ← grim frame loop, backpressure, drop-oldest
  src/takeover.rs   ← AT-SPI-first actuation, uinput fallback, seat guard
  tests/            ← headless start/stop, pointer isolation, kill within 1 s
```

# Setup Sequence
1. Start `sway` with `WLR_BACKENDS=headless`, `WLR_LIBINPUT_NO_DEVICES=1`, a
   dedicated `XDG_RUNTIME_DIR` subdirectory, and a dedicated `WAYLAND_DISPLAY`
   name. Never inherit the user's `WAYLAND_DISPLAY`.
2. Bind `wlr-virtual-pointer` and `zwp-virtual-keyboard` from the harness; move
   the nested pointer by absolute coordinates derived from node bounds, and type
   by keysym.
3. Launch the curated app set inside the session with the nested environment.
4. Capture at 2-5 fps and forward frames on the media socket. Drop frames under
   backpressure; never drop control or consent.
5. On `kill`, stop the app processes, the frame loop, and sway in that order,
   within 1 s. A compositor that refuses to exit is `SIGKILL`ed and recorded.
6. For takeover, act on the named window only: AT-SPI `DoAction` first; uinput
   absolute tablet only when the node offers no action. Turn the indicator amber
   and name the window on the consent card.

# Why this shape
- **Isolation is the feature.** A second pointer on the user's seat is a race the
  user loses. A nested seat has one pointer because it has one seat, and the user
  is not in it.
- **The live view is the contract.** The user can see what the agent sees without
  the agent touching the user's screen. That is what makes background work
  trustworthy.
- **Takeover is explicit.** It changes whose seat is being driven, so it is a
  mode, not an inference, and it is announced before the first click.
- **Curated apps, honest limits.** A nested session cannot do DRM or portal
  camera. Saying so in the UI is better than a task that half-works.

# Connections
- **Consumes:** `input-action-result` (the chosen method and args) from
  `ui-action`; `ui-state-snapshot` for node bounds inside the session.
- **Produces:** `agent-desktop` (the running session),
  `view-frame` (media channel), and `session-state` (idle, starting, running,
  take-over, stopping, failed) for the UI.

# Open Questions
Operator decision already listed in the build plan: audio from the agent desktop
is audible by default with a mute setting. This card assumes that; if it changes,
only the audio routing changes.

# Implementation Notes
- **One compositor per session.** A shared compositor for two sessions confuses
  focus and capture. The cost is one sway process per active session.
- **Frame budget.** JPEG at quality 70, max 1280×720, 5 fps. A frame older than
  300 ms is dropped, not queued.
- **Env is constructed, not inherited.** `WAYLAND_DISPLAY`, `XDG_RUNTIME_DIR`,
  `XDG_SESSION_TYPE`, and a minimal `PATH`. No `DISPLAY`, no session bus, no
  `SSH_AUTH_SOCK`.
- **Teardown is ordered and timed.** App → capture → compositor. Each step has a
  1 s deadline; a kill reports which step overran.
- **Doctor checks.** `sway` present, screencopy available, `/dev/uinput` present
  and the user in the `automatron` group, re-login needed.
