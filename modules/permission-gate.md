---
module: permission-gate
status: drafted
consumes: []
produces: [access-decision]
last-updated: 2026-09-26
---

# What it does
Manages the scoped-consent model by validating paths against an allow-list.
Handles out-of-scope access requests and manages the operator consent flow.

# In Use
- OS Path Libraries - For normalizing and resolving absolute paths to prevent traversal attacks.
- JSON/YAML - For persisting the allow-list and audit logs.

# Excluded
- Full OS Sandboxing - Too heavy; the harness relies on a permission-gate rather than a kernel-level jail.

# Tech Stack & Structure
The module will be implemented as a stateful singleton. It maintains an in-memory `Set` of allowed root directories and a `Map` of explicitly denied sub-paths. 

Internal Logic:
1. **Normalization**: All incoming paths are converted to absolute, canonical forms to prevent `../` bypasses.
2. **Validation**: A path is granted if it resides within any root in the allow-list AND is not explicitly denied.
3. **Request Flow**: If validation fails, it triggers an asynchronous `request_access` event that pauses the calling thread until the operator returns a boolean.

# Connections
- **Consumes**: None.
- **Produces**: `access-decision` (Boolean) - Provided to `fs-shell-executor` via a synchronous check function.

# Open Questions
- Should the allow-list persist across reboots, or should the operator re-grant scope at each session start?

# Build Notes
Ensure path normalization is the very first step of every check. The audit log must record the path, the reason provided by the agent, and the operator's decision.
