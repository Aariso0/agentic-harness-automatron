# Project Constraints

These global decisions apply to all modules in the Agentic Desktop Automation Harness.

## Technical Must-Haves
- **Low Latency**: The harness is in the perception-action hot path. Minimize round trips and payload sizes.
- **Stability**: Interfaces must be stable contracts; underlying OS dependencies (UI-tree, HID) are treated as black boxes.
- **Auditability**: All out-of-scope filesystem access must be synchronously logged to `audit/audit.log` (`fsync` / `sync_data()`).
- **Deny Precedence**: `denied_paths` strictly and unconditionally override any allowed paths.

## Forbidden
- **No Logic in Harness**: The harness does not plan or reason; it only executes and gates.
- **No Sudo/Destructive Commands**: `execute_command` must block `sudo`, `rm -rf`, etc.
- **No Blind Execution**: The harness must only function when the UI elements are on screen (fail-safe).
- **No Access Outside Workspace**: Agents and harness modules must not inspect or touch directories outside the project root (`/mnt/shareddata/projects/agentic harness`).
- **No Async/Buffered Audit Logging**: Audit writes cannot use buffered or asynchronous background writers that could drop events on crashes.
