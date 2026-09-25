# Project Constraints
Global must-use/must-avoid decisions for all modules.

## Hard No's
- **No Agent Logic**: The harness must not contain any planning, reasoning, or decision-making logic. It is a pure primitive provider.
- **No Unrestricted Access**: No filesystem or shell operation may occur outside the granted scope without explicit user consent.
- **No Destructive Commands**: `sudo`, `rm -rf`, and `rmdir` are strictly forbidden within `execute_command`.
- **No Blind Operation**: The harness must only operate when the status UI element is visible on screen (fail-safe).

## Global Requirements
- **Opaque Dependencies**: UI-tree extraction and HID drivers are treated as black-box services.
- **Low Latency**: Every call is in the "hot path" of the agent's perception-action loop; minimize overhead.
- **Auditability**: All out-of-scope access requests must be logged.
