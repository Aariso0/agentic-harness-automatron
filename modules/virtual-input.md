---
module: virtual-input
status: drafted
consumes: [input-request]
produces: [input-action-result]
last-updated: 2026-11-03
---

# What it does
Injects pointer and keyboard events into exactly two places: the **agent
desktop's own seat** (the default) and the **user's seat during an explicit
takeover**. It owns the action queue, the per-event deadline, and the guarantee
that an emergency stop clears the queue before another event is sent. It does no
planning, no language parsing, and no coordinate selection.

# In Use
- [wayland-client](https://crates.io/crates/wayland-client) — bind the nested
  session's `wlr-virtual-pointer` and `zwp-virtual-keyboard`. 0.31.15, MIT.
- [wayland-protocols-wlr](https://crates.io/crates/wayland-protocols-wlr) —
  generated protocol bindings. 0.3.12, MIT.
- [evdev](https://crates.io/crates/evdev) — uinput absolute tablet for takeover
  only. 0.13.2, `Apache-2.0 OR MIT`.
- [tokio](https://tokio.rs/) — the queue, per-event timers, cancellation.
- [tokio-util](https://docs.rs/tokio-util/) — the stop token the queue checks
  before every event.
- [serde](https://serde.rs/) — the request and result payloads.

### License audit
Checked 2026-11-03.

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| wayland-client 0.31.15 | `MIT` | Allowed | MIT only. | None |
| wayland-protocols-wlr 0.3.12 | `MIT` | Allowed | MIT only. | None |
| evdev 0.13.2 | `Apache-2.0 OR MIT` | Allowed | Elect MIT. | None |
| tokio 1.54.1 | `MIT` | Allowed | MIT only. | None |
| tokio-util 0.7.20 | `MIT` | Allowed | MIT only. | None |

`uinput` (WTFPL) is rejected: permissive but off the allow-list, and `evdev`
covers the interface. Python, `pynput`, and a model-driven action loop are
removed from this module entirely.

# Excluded
- **Planning or natural-language parsing.** The request is already a typed
  action with a resolved target. A model in this process is the "logic in the
  harness" violation.
- **`sudo` and a setuid helper.** Takeover uses `/dev/uinput` through a udev
  group; no elevation at runtime.
- **X11-only global injection.** XTest is not the default path; it does not work
  on Wayland and it writes to the user's seat.
- **Pointer events in agent mode.** The nested session's virtual pointer is the
  only pointer used there. The host pointer never moves.
- **Free coordinates from a caller.** A pointer request carries a node-derived
  point in the snapshot's `CoordSpace`; a mismatch is a hard error.
- **A queue that ignores the stop flag.** Every dequeue re-checks the token; a
  stop does not wait behind a backlog.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| Agent-desktop pointer | `wlr-virtual-pointer` | protocol version pinned at build | Absolute motion and buttons on the nested seat. |
| Agent-desktop keyboard | `zwp-virtual-keyboard` | protocol version pinned at build | Keysyms, modifiers, and text entry without a host device. |
| Takeover pointer | `evdev` uinput absolute tablet | `=0.13.2` | Works on X11 and Wayland; absolute positioning matches node bounds. |
| Runtime | `tokio` | 1.54.1 | One queue, bounded latency, cancellation. |
| Stop | `tokio-util` token | 0.7.20 | Checked before every event, not once per batch. |
| Deadline | 250 ms per event | — | A wedged compositor is a typed failure, not a hang. |

# File & Folder Layout
```
crates/virtual-input/
  Cargo.toml
  src/lib.rs        ← InputEngine: enqueue(request), stop(), status()
  src/queue.rs      ← bounded queue, stop check, per-event deadline
  src/agent_seat.rs ← wlr-virtual-pointer + zwp-virtual-keyboard
  src/takeover.rs   ← uinput tablet, seat guard, absolute bounds mapping
  src/keys.rs       ← keysym/UTF-8 handling and modifier state
  tests/            ← queue drain on stop, pointer isolation, bounds mismatch,
                       device loss, key-repeat
```

# Setup Sequence
1. On session start, bind the nested session's seat: `wlr-virtual-pointer` and
   `zwp-virtual-keyboard`. If either is missing, the session is read-only and
   `doctor` names the missing protocol.
2. Accept a request: `{session, action, target, args}` where `target` is a node
   id and `args` is already resolved by `ui-action`. Reject an unknown action
   with `InvalidRequest`.
3. Enqueue and check the stop token. Send one event, wait for the deadline, and
   record the result. A timeout cancels the rest of the batch.
4. In takeover, open the uinput tablet lazily, map the node's bounds to the
   tablet's absolute range, and close the device when the task ends. Never keep
   it open while idle.
5. On `stop`, clear the queue, release any pressed key or button, and return
   `Cancelled` for everything that did not run.

# Why this shape
- **Two seats, two mechanisms.** The nested seat is addressable through wlroots
  virtual protocols; the user's seat is not, on Wayland. Making that explicit
  prevents a "works on my X11" assumption.
- **Release on stop.** A cancelled batch can leave Ctrl held down. The stop path
  releases modifiers and buttons before it reports; otherwise the user's next
  keystroke is wrong.
- **The queue is the safety boundary.** A kill that races a queued click is
  stopped at the dequeue, not after it. One check per event is cheap enough.
- **No model here.** This module is the last mile. It trusts the action and the
  target because `ui-action` resolved them; it still validates bounds and
  capability, because defence in depth is cheap at this layer.

# Connections
- **Consumes:** `input-request` from `ui-action` — a typed action against a
  resolved node, never a raw prompt.
- **Produces:** `input-action-result` — `{sent, method, latency_ms}` or a typed
  failure (`Cancelled`, `CoordinateSpaceMismatch`, `DeviceUnavailable`,
  `Timeout`).

# Open Questions
None. The takeover device and the nested-seat protocols are decided; coverage is
a Gate 1/Gate 3 measurement.

# Implementation Notes
- **Keysym, not keycode.** The request carries a keysym or a UTF-8 string;
  keycodes are layout-dependent and wrong on the first non-US layout.
- **Absolute only in takeover.** Relative motion drifts and is unverifiable; the
  node's centre is the target.
- **One device, one owner.** The uinput tablet is opened by this process only;
  the compositor does not also create one.
- **Bounds mismatch is hard.** If the node's `CoordSpace` differs from the
  session's, the request fails (R12.5); a silent conversion clicks the wrong
  place.
