---
module: file-command-exec
status: drafted
consumes: [permission-decision]
produces: [execution-result]
last-updated: 2026-09-26
---

# What it does
Executes filesystem and shell operations on the host OS, ensuring all actions are validated by the `fs-permission-gate` and strictly following the "No Sudo/No Destructive" rule.

# In Use
- [harness-bash](https://crates.io/crates/harness-bash) - Handles shell execution with built-in support for inactivity timeouts, CWD management, and output truncation (spill-to-file).
- [agnt](https://docs.rs/crate/agnt/latest) - Used for its robust path canonicalization logic to prevent directory traversal attacks (`..` escapes).
- [tokio::process](https://docs.rs/tokio/latest/tokio/process/index.html) - Asynchronous process management to ensure the harness remains responsive during long-running commands.

# Excluded
- [polaris_shell](https://docs.rs/polaris_shell/latest/polaris_shell/index.html) - Rejected because we already have a dedicated `fs-permission-gate` module; adding another layer of policy logic would be redundant and increase latency.
- [std::process::Command](https://doc.rust-lang.org/std/process/struct.Command.html) - Rejected as a primary interface because it lacks the built-in agentic governance (timeout/truncation) provided by `harness-bash`.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| Shell Engine | harness-bash | 0.0.49 | Specialized for agentic use: manages output volume and process lifecycles. |
| Path Safety | agnt | 0.3.2 | Provides audited path canonicalization and structural sandbox checks. |
| Process Runtime | tokio | 1.36+ | Non-blocking execution of shell commands. |
| OS Interface | Rust Std | 1.80+ | Direct, low-latency access to `std::fs`. |

# File & Folder Layout
- `src/exec/mod.rs` - Primary execution coordinator; bridges `fs-permission-gate` decisions to OS calls.
- `src/exec/fs.rs` - Implementations of `read_file`, `write_file`, and `list_directory`.
- `src/exec/shell.rs` - Wrapper around `harness-bash` for `execute_command`.
- `src/exec/validator.rs` - Logic for the "No Sudo/No Destructive" filter (regex-based blocking of `rm -rf`, `sudo`, etc.).
- `src/exec/output.rs` - Handles the "spill-to-file" logic for oversized command output.

# Setup Sequence
1. Add `harness-bash` and `agnt` to `Cargo.toml`.
2. Implement the `ExecutionEngine` struct that requires a `permission-decision` before calling any internal method.
3. Build the `validator.rs` filter using a strict blocklist of destructive command patterns.
4. Integrate `harness-bash` for shell execution to handle output truncation.

# Why this shape
This module is designed as a "dumb" executor. It doesn't decide *if* a command should run—it delegates that to the `fs-permission-gate`. By combining `harness-bash` (for process governance) with `agnt` (for path safety), we ensure that the agent cannot bypass the scope via symlinks or directory traversal, and that it cannot crash the harness by producing 1GB of stdout.

# Connections
- **Consumes**: `permission-decision` (From `fs-permission-gate`). The executor will only proceed if the decision is `granted`.
- **Produces**: `execution-result` (Structured output containing stdout, stderr, exit code, or a permission error).

# Open Questions
- Should "destructive commands" be blocked via simple regex or via a formal AST parser for the shell? (Assuming regex for the MVP, but the `validator.rs` is isolated for future upgrades).

# Build Notes for the Implementing Agent
- **Critical**: All paths must be passed through `agnt`'s canonicalization logic before being sent to `std::fs` or `harness-bash`.
- Implement the "No Sudo" rule at the very top of the `execute_command` call to fail fast.
- Use `tokio::process` to ensure that a hanging shell command can be killed by the `session-lifecycle` kill-switch.
