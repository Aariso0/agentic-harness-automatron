# Virtual Input & UI Action — Recent Changes Documentation

**Date:** 2026-12-22  
**Scope:** Workspace integration of `virtual-input` (and companion `ui-action`) per [`modules/virtual-input.md`](../../modules/virtual-input.md), [`modules/ui-action.md`](../../modules/ui-action.md), and [`PLAN.md`](../../PLAN.md).

---

## 1. Why These Changes Were Made

The original `Virtual_Input/` folder contains a working standalone **v1 prototype** (C `vdev` binary writing to `/dev/uinput`, a Rust TCP bridge on `127.0.0.1:8888`, Python harnesses, and stress tests).

In [`docs/decisions.md`](../../docs/decisions.md), the project moved to a **two-seat, rootless v2 architecture**:
- **No `uinput` everywhere** (it hijacks the user's real pointer and required `sudo`).
- **No standalone TCP server or raw keycodes** outside the Cargo workspace.
- **No model or planning inside the harness** — actions must be typed, revision-checked, permission-gated, audited before execution, and cancellable within a bounded queue.

All pre-existing files (`Virtual_Input/`, `src/`, `ui/`, `crates/backend-*`, `crates/mcp*`, `crates/ui-introspection*`) were **preserved untouched**.

---

## 2. Architecture & Control Flow

```mermaid
flowchart LR
    UI["ui-introspection\n(UITreeNode + revision)"] --> UA["crates/ui-action\nActionService"]
    Gate["ActionGate\n(fs-permission-gate seam)"] --> UA
    Audit["AuditSink\n(written BEFORE mutation)"] --> UA
    UA -->|"1. AT-SPI first"| Backend["UiActionBackend\n(native actions)"]
    UA -->|"2. Fallback only when\nno native action offered"| VI["crates/virtual-input\nInputEngine"]
    VI --> Q["InputQueue\n(bounded, 250ms deadline,\nstop-before-dequeue)"]
    Q --> Agent["AgentSeat\nwlr-virtual-pointer +\nzwp-virtual-keyboard"]
    Q --> Takeover["TakeoverController\nlazy /dev/uinput\nabsolute tablet"]
```

---

## 3. Summary of Files Changed / Created

### Modified Existing Files (minimal workspace registration only)
| File | Exact Change |
|---|---|
| [`Cargo.toml`](../../Cargo.toml) | Added `exclude = ["crates/desktop-ui"]` (pre-existing untracked folder without a `Cargo.toml`), `virtual-input = { path = "crates/virtual-input" }`, and `ui-action = { path = "crates/ui-action" }` under `[workspace.dependencies]`. |
| [`Cargo.lock`](../../Cargo.lock) | Added lockfile entries for `virtual-input` and `ui-action` only (no existing crate versions bumped). |

### New Crate: `crates/virtual-input/`
| File | Purpose |
|---|---|
| [`Cargo.toml`](Cargo.toml) | Workspace member using existing workspace deps (`tokio`, `tokio-util`, `serde`, `serde_json`, `thiserror`, `tracing`, `ui-introspection`). Feature gates `wayland-seat` and `evdev-takeover` reserved for real Linux crates. |
| [`README.md`](README.md) | Crate usage, pinned Linux dependency versions, `/dev/uinput` udev rule (no `sudo` / R28.1), and verification commands. |
| [`src/lib.rs`](src/lib.rs) | `InputEngine` (`enqueue`, `stop`, `reset_stop`, `status`), typed `InputRequest` / `InputAction` / `SessionTarget` / `InputActionResult`, `InputError` (`InvalidRequest`, `Cancelled`, `CoordinateSpaceMismatch`, `DeviceUnavailable`, `Timeout`), and `EngineStatus`. On `stop()`, releases all agent inputs and closes the takeover uinput tablet. |
| [`src/keys.rs`](src/keys.rs) | Layout-independent keysym / UTF-8 types, `Modifier`, `MouseButton`, and `ModifierState` tracker draining releases in order: keys → modifiers → buttons. |
| [`src/queue.rs`](src/queue.rs) | Bounded `tokio` FIFO queue (default capacity `64`, default per-event deadline `250 ms`). Re-checks `CancellationToken` before **every dequeue**; a timeout cancels the remaining batch and releases held inputs; `stop()` drains queued items immediately with `Cancelled`. |
| [`src/agent_seat.rs`](src/agent_seat.rs) | `AgentSeat` + `AgentSeatTransport` trait seam for `wlr-virtual-pointer` / `zwp-virtual-keyboard`. Reports read-only and names missing protocols for `doctor`. Hard-rejects `CoordSpace` mismatches. Includes `UnavailableAgentSeat` fallback. |
| [`src/takeover.rs`](src/takeover.rs) | `TakeoverController` + `TakeoverDevice` trait seam for the explicit-takeover `/dev/uinput` absolute tablet. Opens lazily on first takeover action, maps node bounds center to `[0..=abs_max]` (`map_to_absolute()`), closes on `close()` / `stop()`, and hard-rejects `CoordSpace` mismatches. Includes `UnavailableTakeoverDevice` fallback. |
| [`tests/integration_test.rs`](tests/integration_test.rs) | 6 integration tests covering queue drain on stop + release of held inputs + takeover close-on-stop, pointer isolation, `CoordSpace` mismatch, device loss / read-only reporting, key-repeat with modifiers, and timeout batch cancellation. |

### New Crate: `crates/ui-action/`
| File | Purpose |
|---|---|
| [`Cargo.toml`](../ui-action/Cargo.toml) | Workspace member depending on `ui-introspection` and `virtual-input`. |
| [`src/lib.rs`](../ui-action/src/lib.rs) | `ActionService` (`candidates()`, `act()`), `ActionError`, `ActRequest`, `ActResult`, `ActionAuditEntry`, and trait seams (`SnapshotSource`, `UiActionBackend`, `ActionGate`, `AuditSink`). |
| [`src/score.rs`](../ui-action/src/score.rs) | Deterministic actionable-role filtering (matching `ui-introspection`'s `Role` enum), task tokenization, and overlap/focus/role scoring. |
| [`src/candidates.rs`](../ui-action/src/candidates.rs) | `enumerate_candidates()` — keeps visible, enabled, named, non-degenerate-bounds actionable nodes, sorts deterministically, and caps at **`MAX_CANDIDATES = 32`**. |
| [`src/fallback.rs`](../ui-action/src/fallback.rs) | Bounds-derived pointer/keyboard fallback calling `virtual_input::InputEngine::enqueue()` with strict `CoordSpace` verification. |
| [`src/act.rs`](../ui-action/src/act.rs) | Exact execution order: stale-revision check → re-resolve node → disabled check → offered native actions → permission gate → **audit written before mutation** → native invoke or `virtual-input` fallback → `invalidate()`. |
| [`tests/integration_test.rs`](../ui-action/tests/integration_test.rs) | 7 integration tests covering the ≤32 cap, stale revision rejection, `NodeGone`, disabled node refusal, audit-before-invoke ordering, `virtual-input` fallback, and permission denial. |

---

## 4. Verification Results

All checks were run offline against the workspace:

| Command | Result |
|---|---|
| `cargo test -p virtual-input --offline` | **6 passed, 0 failed** (`0.04s`) |
| `cargo test -p ui-action -p virtual-input --offline` | **13 passed, 0 failed** (`7` in `ui-action`, `6` in `virtual-input`) |
| `cargo clippy -p virtual-input --all-targets --offline` | **Passed** (0 errors/warnings in `virtual-input`) |
| `cargo fmt -p virtual-input -- --check` | **Passed** |

---

## 5. Remaining Work Outside This Offline Environment

The software contracts, safety guarantees, queues, and test suites for `virtual-input` and `ui-action` are complete. To finish full end-to-end hardware integration:

1. **Download and wire real Linux backend crates** (when online):
   - `wayland-client = "0.31.15"` and `wayland-protocols-wlr = "0.3.12"` behind feature `wayland-seat` in `crates/virtual-input/src/agent_seat.rs`.
   - `evdev = "=0.13.2"` behind feature `evdev-takeover` in `crates/virtual-input/src/takeover.rs`.
2. **Gate 3 verification (`PLAN.md`):** Test headless `sway` + virtual pointer + virtual keyboard + capture on Ubuntu 24.04 and Fedora 40 without moving the user's pointer.
3. **Host wiring (other modules' phases):**
   - Move `UiActionBackend` from `crates/ui-action/src/lib.rs` into `crates/backend-trait/src/lib.rs` when ready to modify existing crates.
   - Implement `backend-linux` (Phase 1) and `desktop-session` (Phase 7).
   - Mount `ui.candidates` and `ui.act` in `mcp-host` / `src/main.rs` once those backends are connected.
