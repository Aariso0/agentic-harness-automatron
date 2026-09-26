---
module: virtual-input
status: drafted
consumes: []
produces: [input-action-result]
last-updated: 2026-09-26
---

# What it does
Provides a virtual mouse and keyboard interface to act on the host OS, implementing smooth movements, batching, and the mandatory interrupt/checkpoint system.

# In Use
- [useHID](https://github.com/jiusanzhou/usehid) - The core input engine. Chosen for its "agent-ready" design, native support for human-like mouse "tweens," and robust cross-platform support (Windows, macOS, and Linux including Wayland).
- [tokio](https://tokio.rs/) - Manages the asynchronous sequencing of input batches.

# Excluded
- [enigo](https://github.com/enigo-rs/enigo) - Rejected as it lacks the built-in "agentic" features like smooth tweening and higher-level batching APIs, requiring more boilerplate for human-like movement.
- [monio](https://github.com/huakunshen/monio) - Rejected because its focus is on input *hooking* (listening) rather than simulation, which is the primary requirement here.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| Input Engine | useHID | Latest | Purpose-built for AI agents; includes smooth movements and cross-platform stability. |
| Runtime | Rust | 1.80+ | Direct access to OS HID drivers with zero-overhead. |
| Sequencing | tokio | 1.36+ | Handles asynchronous batching and the interrupt mechanism. |

# File & Folder Layout
- `src/input/mod.rs` - Public API for `move_mouse`, `click`, `type_text`, and `key_combo`.
- `src/input/sequencer.rs` - The batching engine; manages queues of input actions and handles the "checkpoint" system.
- `src/input/tweens.rs` - Logic for human-like mouse movement curves (Bezier/Ease-in-out).
- `src/input/interrupt.rs` - Implementation of the "emergency halt" and UI-state check between batch steps.
- `src/input/driver_bridge.rs` - Low-level mapping to the `useHID` API.

# Setup Sequence
1. Add `useHID` and `tokio` to `Cargo.toml`.
2. Implement the `InputSequencer` to manage queues of actions.
3. Configure the "Tween" curves in `tweens.rs` for natural mouse movement.
4. Build the `interrupt.rs` bridge that allows the `session-lifecycle` kill-switch to clear the input queue immediately.

# Why this shape
Using `useHID` allows the harness to implement "human-like" interactions out of the box, reducing the likelihood of being flagged by basic anti-automation systems. The dedicated `sequencer.rs` and `interrupt.rs` logic directly satisfies the Efficiency Requirement (§6) for input batching and the "checkpoint" system, ensuring the agent doesn't blindly execute a 10-step macro if a pop-up appears on step 2.

# Connections
- **Produces**: `input-action-result` (A confirmation of the action's completion and the final cursor coordinates).

# Open Questions
- Should the "checkpoint" system be automatic (every X milliseconds) or explicitly requested by the Controller? (Assuming a hybrid: automatic for long batches, explicit for critical actions).

# Build Notes for the Implementing Agent
- **Failsafe**: Implement the "corner-of-screen" trigger (supported by `useHID`) as a secondary hardware-level kill-switch.
- **Timing**: Use `tokio::time::sleep` for the intervals between typed characters to avoid triggering "input flood" protections in some OSs.
- **Coordinates**: Ensure all coordinates are normalized to a 0-1 scale or mapped correctly to the current display resolution before passing them to `useHID`.
