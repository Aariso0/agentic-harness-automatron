---
module: fs-shell-executor
status: drafted
consumes: [access-decision]
produces: [execution-result]
last-updated: 2026-09-26
---

# What it does
Provides secure, jailed filesystem access and shell command execution.
Translates high-level agent requests into validated OS calls with strict output bounding.

# In Use
- Python `subprocess` - Using `shell=False` and `argv` lists to prevent command injection.
- `ai-shell` - For token-aware, jailed implementations of common Unix tools (`ls`, `grep`, `find`).
- OS Path Libraries - For canonicalizing paths before validation.

# Excluded
- `shell=True` - Explicitly forbidden to prevent shell metacharacter interpretation.
- Generic `execute_bash` tool - Replaced by a "typed" interface of specialized tools to limit the attack surface.

# Tech Stack & Structure
The module is implemented as a stateless execution engine that acts as the primary interface between the `api-gateway` and the host OS.

Internal Logic:
1. **The Validation Pipeline**: Every request first passes through the `permission-gate`. The executor will not initiate any OS call unless a positive `access-decision` is returned for the target path/resource.
2. **Command Construction**: 
   - For common tasks (reading files, listing directories), it uses the `ai-shell` Python reimplementations to ensure the agent remains jailed to the approved root.
   - For approved external binaries (e.g., `git`), it uses `subprocess.run` with `shell=False`, passing arguments as a strict list to ensure the OS treats them as literals.
3. **Output Bounding**: To prevent context window exhaustion, the module implements a "Token Guard." It reads command output in chunks and truncates results that exceed a predefined limit, returning a summary and a "more" flag to the agent.
4. **Resource Constraints**: Every execution is wrapped in a timeout and memory cap (via `RLIMIT` or subprocess timeouts) to prevent accidental or malicious Denial-of-Service (e.g., `cat /dev/urandom`).

# Connections
- **Consumes**: `access-decision` (Boolean) - Consults `permission-gate` before every filesystem or shell operation.
- **Produces**: `execution-result` (Object) - Returns `{ status: "success"|"error", stdout: string, stderr: string, truncated: boolean }` to the `api-gateway`.

# Open Questions
- Should we implement a "Dry Run" mode where the agent can see exactly what command would be executed before it happens?
- Do we need a secondary "Security LLM" to audit "Red" risk commands, or is the binary allow-list sufficient?

# Build Notes
The "No Shell" rule is absolute. Any implementation that uses `shell=True` or string-interpolated commands must be rejected. Path canonicalization must occur before the `permission-gate` check to prevent `../` traversal.
