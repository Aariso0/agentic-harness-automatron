---
module: virtual-input
status: drafted
consumes: []
produces: [input-action-result]
last-updated: 2026-09-27 (license audit: both items Allowed; useHID pinned to Latest rather than a version, verdict checked at 0.1.2)
---

# What it does
Provides a virtual mouse and keyboard interface to act on the host OS, implementing smooth movements, batching, and the mandatory interrupt/checkpoint system.

# In Use
- [useHID](https://github.com/jiusanzhou/usehid) - The core input engine. Chosen for its "agent-ready" design, native support for human-like mouse "tweens," and robust cross-platform support (Windows, macOS, and Linux including Wayland).
- [tokio](https://tokio.rs/) - Manages the asynchronous sequencing of input batches.

### License audit
Checked 2026-09-27 against the crates.io registry API and the vendored `.crate` tarball, not against memory. Project model: **closed source, commercial** (see `_shared/project-constraints.md` § Licensing).

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| useHID (crates.io `usehid` 0.1.2) | `MIT` | Allowed | MIT, the crate's only published version. No notice or attribution duty beyond the bundled license file. | None |
| tokio 1.36+ | `MIT` | Allowed | MIT only, no Apache duties attached. | None |

> The card's `Exact stack` row pins useHID to "Latest" rather than a version, and the only release ever published is 0.1.2 (2026-02-20) — so "Latest" currently resolves to it, but the row should still carry the version. Note for the module-blueprint skill, not a licensing question: the `# In Use` link points at the GitHub repo and describes a Rust engine, while `jiusanzhou/usehid` is the source of a Node/TypeScript HID package; the crates.io `usehid` crate is the Rust one and is what was audited here.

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
