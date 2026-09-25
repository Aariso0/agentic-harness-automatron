---
module: session-manager
status: drafted
consumes: []
produces: [session-state]
last-updated: 2026-09-26
---

# What it does
Manages the background harness process lifecycle, including startup and termination.
Controls the mandatory status UI element and the global emergency kill shortcut.

# In Use
- OS-native UI Toolkit (e.g., Electron, PyQt, or Tauri) - For the persistent, always-on-top status indicator.
- Global Hotkey Library - For registering the system-wide emergency termination shortcut.

# Excluded
- Complex User Settings UI - The status element is a minimal indicator; full configuration is handled elsewhere.

# Tech Stack & Structure
Implemented as a persistent background daemon with a lightweight UI thread. 

Internal Components:
1. **Lifecycle Controller**: Manages the `start_session` and `stop_session` logic, ensuring clean cleanup of child processes and virtual input hooks.
2. **Status Overlay**: A small, non-interactive (or minimally interactive) UI window that remains visible to the user. It must be "Always on Top" to satisfy the fail-safe requirement.
3. **Termination Listener**: A high-priority listener for the global hotkey that triggers an immediate, non-graceful shutdown of the harness.

# Connections
- **Consumes**: None.
- **Produces**: `session-state` (Boolean/Status) - Indicates to `api-gateway` whether the harness is operational and the UI is attached.

# Open Questions
- Which specific global hotkey is most intuitive for the emergency kill switch across different OS platforms?
- Should the status UI provide a visual log of recent agent actions, or just a "Working/Idle" indicator?

# Build Notes
The "Always on Top" property of the status UI is a hard security requirement. The kill shortcut must be registered at the highest possible priority to ensure it works even if the agent is causing system instability.
