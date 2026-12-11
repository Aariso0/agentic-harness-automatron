---
module: file-command-exec
status: drafted
consumes: [permission-decision]
produces: [execution-result]
last-updated: 2026-09-27 (license audit: all 3 items Allowed; found that the pinned harness-bash 0.0.49 does not exist on crates.io and needs redoing by the module-blueprint skill)
---

# What it does
Executes filesystem and shell operations on the host OS, ensuring all actions are validated by the `fs-permission-gate` and strictly following the "No Sudo/No Destructive" rule.

# In Use
- [harness-bash](https://crates.io/crates/harness-bash) - Handles shell execution with built-in support for inactivity timeouts, CWD management, and output truncation (spill-to-file).
- [agnt](https://docs.rs/crate/agnt/latest) - Used for its robust path canonicalization logic to prevent directory traversal attacks (`..` escapes).
- [tokio::process](https://docs.rs/tokio/latest/tokio/process/index.html) - Asynchronous process management to ensure the harness remains responsive during long-running commands.

### License audit
Checked 2026-09-27 against the crates.io registry API and the vendored `.crate` tarballs, not against memory. Project model: **source-available, commercial under SACL 1.0** (see `_shared/project-constraints.md` § Licensing).

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| harness-bash (card pins 0.0.49) | `MIT` | Allowed | MIT at every published version; the tarball vendors an `LICENSE` file. No notice or attribution duty beyond keeping that file. | None — but see the pin defect below |
| agnt 0.3.2 | `MIT OR Apache-2.0` | Allowed | Dual-licensed. Both `LICENSE-MIT` and `LICENSE-APACHE` exist in the upstream repo, so the project may elect MIT. | None |
| tokio::process (part of tokio 1.36+) | `MIT` | Allowed | Submodule of the MIT-licensed `tokio` crate; inherits tokio's terms. | None |

> **Pin defect — the pinned version does not exist.** `harness-bash` 0.0.49 returns HTTP 404 from crates.io. The crate's entire published history is 0.1.0, 0.1.1, 0.2.0, 0.2.1 (first published 2026-04-22); there has never been a 0.0.x release. The license verdict is unaffected — MIT throughout — but the version this card claims to have measured cannot be the version a build resolves, and `harness-bash` supplies the timeout and output-truncation behaviour the harness's latency constraint depends on. Per `_shared/project-constraints.md` ("measure it, never infer from a version or name"), this pin needs correcting to a real release by the module-blueprint skill before it can be relied on. **Not resolved by this audit.**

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


----------------------------------------------------------

UPDATED IMPLEMENTATION DECISION 

1. How Permissions are Checked (The Confused Deputy)

    Original Blueprint: The module consumed a PermissionDecision. This meant the AI or another part of the code would say, "Here is my approved permission slip," and pass it into the function.

    Our Change: The ExecutionEngine now holds a direct link to the FsPermissionGate. The engine itself asks for permission at the exact millisecond before execution. No one can hand it a fake or reused slip.

    Reason for Change (Security Vulnerability): To prevent a "confused deputy" attack. If the engine accepted permission slips from callers, a hallucinating AI could take a slip meant for read_file("report.txt") and hand it to execute_command("rm -rf /"). By making the engine ask the gate directly, we guarantee the permission matches the exact action being performed.

2. The Shape of the Output

    Original Blueprint: Dictated that read_file, write_file, and execute_command all produced a single ExecutionResult containing stdout (text).

    Our Change: We split this up. Shell commands return ExecutionResult (with stdout, stderr), while file operations return FileReadResult (with a raw byte array Vec<u8>).

    Reason for Change (Data Integrity & Crash Prevention): Forcing file contents into a text-based stdout field breaks when the AI tries to read a binary file (like a .png image or a SQLite database). Treating file data as raw bytes prevents type-casting crashes and data corruption.

3. Handling Errors vs. Failed Commands

    Original Blueprint: Stated the output would contain "stdout, stderr, exit code, or a permission error." This meant a security block was grouped inside the same structure as a command that ran but failed.

    Our Change: We strictly separated them. A security block never runs and returns an Err(PolicyBlocked). A command that runs but fails (like a typo) returns Ok(ExecutionResult) with an error code.

    Reason for Change (Audit Logging & AI Learning): If the AI gets a generic error, it doesn't know if the command had a typo or if it broke a security rule. Separating them ensures our security audit logs are 100% accurate, and the AI knows exactly why it failed so it can correct its behavior.

4. The Spill-to-File Safety (Output Truncation)

    Original Blueprint: Relied on harness-bash to truncate massive outputs, which by default spills the extra text into the host computer's ungated system /tmp directory.

    Our Change: We are configuring the ExecutionEngine to force harness-bash to spill extra output into a hidden folder (.automatron/spill) strictly inside the approved workspace.

    Reason for Change (Workspace Confinement): The core rule of the agent is "No Outside Workspace." Letting it write gigabytes of text into the host's /tmp folder violates the sandbox. Moving the spill path inside the workspace ensures that if the AI wants to read that spilled text, it must legally pass the Permission Gate again.

5. Dependency Versions

    Original Blueprint: Pinned harness-bash to version 0.0.49.

    Our Change: We updated the dependency to the valid 0.2.1 release.

    Reason for Change (Build Failure): Version 0.0.49 never actually existed on the Rust package registry (it returns a 404 error). We had to change it to a real, existing version so the code would compile and run.