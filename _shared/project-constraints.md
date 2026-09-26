# Project Constraints

These global decisions apply to all modules in the Agentic Desktop Automation Harness.

## Technical Must-Haves
- **Low Latency**: The harness is in the perception-action hot path. Minimize round trips and payload sizes.
- **Stability**: Interfaces must be stable contracts; underlying OS dependencies (UI-tree, HID) are treated as black boxes.
- **Auditability**: All out-of-scope filesystem access must be logged.

## Forbidden
- **No Logic in Harness**: The harness does not plan or reason; it only executes and gates.
- **No Sudo/Destructive Commands**: `execute_command` must block `sudo`, `rm -rf`, etc.
- **No Blind Execution**: The harness must only function when the UI elements are on screen (fail-safe).
