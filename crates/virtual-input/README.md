# `virtual-input`

Two-seat pointer and keyboard injection crate implementing [`modules/virtual-input.md`](../../modules/virtual-input.md).

## Responsibilities
- **Agent desktop seat (default):** `AgentSeat` + `AgentSeatTransport` targeting `wlr-virtual-pointer` and `zwp-virtual-keyboard`. Reports read-only and lists missing protocols in `EngineStatus` for `doctor`. The host pointer never moves.
- **Takeover seat (explicit):** `TakeoverController` + `TakeoverDevice` targeting a lazy `/dev/uinput` **absolute tablet** (`map_to_absolute()`). Closed immediately on `close()` and on `InputEngine::stop()`.
- **Bounded safety queue:** `InputQueue` with `250 ms` per-event deadlines, `CancellationToken` checked before **every dequeue**, batch cancellation on timeout, and release-on-stop (`ModifierState::drain_releases()`).
- **Hard `CoordSpace` validation:** Requests whose `CoordSpace` does not match the target seat fail immediately with `CoordinateSpaceMismatch`.
- **Keysym / UTF-8 only:** No raw layout-dependent keycodes.

## Module Layout
- `src/lib.rs` — `InputEngine`, `InputRequest`, `InputAction`, `InputActionResult`, `InputError`, `EngineStatus`
- `src/queue.rs` — bounded async FIFO queue, stop-before-dequeue, per-event deadline
- `src/agent_seat.rs` — `wlr-virtual-pointer` / `zwp-virtual-keyboard` seam and read-only fallback
- `src/takeover.rs` — lazy `evdev` uinput absolute tablet seam and coordinate mapping
- `src/keys.rs` — keysym/modifier/button state tracker and release-on-stop ordering
- `tests/integration_test.rs` — 6 tests covering queue drain on stop, pointer isolation, `CoordSpace` mismatch, device loss, key-repeat, and timeout batch cancellation

## Enabling Real Linux Backends (Gate 3)
The crate compiles and tests offline with mock/unavailable transports. To wire the real Linux backends on a networked Linux host, add the pinned versions from `modules/virtual-input.md`:
- `wayland-client = "0.31.15"` (under feature `wayland-seat`)
- `wayland-protocols-wlr = "0.3.12"` (under feature `wayland-seat`)
- `evdev = "=0.13.2"` (under feature `evdev-takeover`)

### `/dev/uinput` udev Rule (No `sudo` / No Root Daemon — R28.1)
```udev
KERNEL=="uinput", MODE="0660", GROUP="uinput", OPTIONS+="static_node=uinput"
```
Create the `uinput` group and add the user (requires one re-login).

## Verification
```bash
cargo test -p virtual-input --offline
cargo clippy -p virtual-input --all-targets --offline
cargo fmt -p virtual-input -- --check
```

## Relation to `Virtual_Input/`
The legacy standalone prototype in `../../Virtual_Input/` (C `vdev` binary + TCP bridge on `127.0.0.1:8888` + Python scripts) is preserved untouched. All new harness integration uses this workspace crate through `ui-action`.
