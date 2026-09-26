---
module: input-controller
status: drafted
consumes: [ui-tree-snapshot]
produces: [input-event-result]
last-updated: 2026-09-26
---

# What it does
Translates semantic UI targets into virtual mouse and keyboard events.
Ensures that interactions are precise, verified, and safe, preventing "runaway" automation.

# In Use
- `usehid` - For an agent-ready, JSON-based interface to virtual input and native UI tree awareness.
- `PyAutoGUI` - For stable, cross-platform low-level input simulation and its critical "fail-safe" (mouse-to-corner termination).
- OS-native Input APIs - Windows `SendInput`, macOS `CGEventPost`, and Linux `uinput` (via `usehid`).

# Excluded
- Raw Coordinate-only APIs - Forbidden as the primary interface; the module must consume a `ui-tree-snapshot` to ensure it is clicking a valid semantic element.
- Kernel-level Drivers - Avoided in favor of User-Mode Frameworks (UMDF/DriverKit) to prevent system instability (BSOD/Kernel Panics).

# Tech Stack & Structure
The module is implemented as a **Virtual Input Broker**. It decouples the agent's intent from the raw OS input stream.

Internal Logic:
1. **The Target Resolver**:
   - Consumes the `ui-tree-snapshot`.
   - Maps an element ID (e.g., `[e12]`) to its absolute screen coordinates.
   - Validates that the element is still "visible" and "enabled" via a quick check before firing the event.
2. **The Input Engine**:
   - **Mouse**: Implements "Smooth Movement" (interpolated paths) to avoid triggering anti-automation detections in some apps and to make the agent's actions observable to the user.
   - **Keyboard**: Supports both literal string typing and special key combinations (e.g., `Ctrl+S`). It ensures the target window has focus before sending keystrokes.
3. **The Safety Guard**:
   - **Fail-safe**: Integrates the `PyAutoGUI` corner-kill mechanism.
   - **Input Clamping**: Prevents the agent from clicking outside the physical screen boundaries.
   - **Rate Limiting**: Implements a minimum delay between events to prevent OS-level input flooding.
4. **Interaction Verification**:
   - After sending an input, the module doesn't just return "OK". It waits for a short "settle time" and then triggers a lightweight `ui-introspection` update to verify if the expected UI change occurred (e.g., did the menu actually open?).

# Connections
- **Consumes**: `ui-tree-snapshot` (Object) - Uses the coordinates and IDs from the snapshot to target the correct UI elements.
- **Produces**: `input-event-result` (Object) - Returns `{ action: "click"|"type", target_id: string, success: boolean, verification: "verified"|"unverified" }` to the `api-gateway`.

# Open Questions
- Should the module implement "Human-like" jitter and variable timing to better mimic a real user?
- How should the module handle "invisible" elements that are semantically present but obscured by another window?

# Build Notes
The "Fail-safe" is a non-negotiable requirement. The `input-controller` must ensure that the user can always regain control of the machine by moving the mouse to a corner. Coordination between the `input-controller` and `ui-introspection` is critical—the agent must never "blind-click" on stale coordinates.
