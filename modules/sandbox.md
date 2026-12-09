---
module: sandbox
status: drafted
consumes: [server-manifest]
produces: [sandboxed-server]
last-updated: 2026-11-03
---

# What it does
Launches a third-party MCP server inside a **kernel-enforced sandbox** and
proves the boundary before the server is allowed to register a tool. It applies
bubblewrap namespaces, a Landlock filesystem view, a seccomp allow-list, and
resource limits, then `exec`s the server. A server that fails to start cleanly is
reported as a typed failure, never left half-running.

# In Use
- [bubblewrap](https://github.com/containers/bubblewrap) — user namespaces,
  mounts, PID/IPC/network isolation. LGPL-2.1+; invoked as a separate process,
  not linked. 1.x.
- [landlock](https://crates.io/crates/landlock) — filesystem access control in
  the launcher. 0.4.7, `MIT OR Apache-2.0`.
- [seccompiler](https://crates.io/crates/seccompiler) — seccomp-BPF filter
  compiled from a syscall allow-list. 0.5.0, `Apache-2.0 OR BSD-3-Clause`.
- [nix](https://crates.io/crates/nix) — `setrlimit`, `prctl`, `unshare`, signal
  handling for the launcher. 0.31.3, `MIT`.
- [serde](https://serde.rs/) / [serde_json](https://docs.rs/serde_json/) — the
  server manifest.
- [sha2](https://crates.io/crates/sha2) — fingerprint of the command and files,
  shown on every third-party consent card.

### License audit
Checked 2026-11-03 against crates.io and the upstream project. Project model:
**source-available, commercial under SACL 1.0**.

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| bubblewrap 1.x | `LGPL-2.1-or-later` | Allowed as a separate program | Not linked; the launcher executes the distro binary. No derivative-work duty on our code. | Ship the licence text; record the runtime dependency |
| landlock 0.4.7 | `MIT OR Apache-2.0` | Allowed | Elect MIT. | None |
| seccompiler 0.5.0 | `Apache-2.0 OR BSD-3-Clause` | Allowed | Elect BSD-3-Clause to avoid the Apache NOTICE duty. | None |
| nix 0.31.3 | `MIT` | Allowed | MIT only. | None |
| sha2 | `MIT OR Apache-2.0` | Allowed | Elect MIT. | None |

Landlock and seccomp are kernel interfaces; the crates are thin wrappers. No
kernel module ships.

# Excluded
- **A container runtime.** Docker, Podman, and containerd are daemons with their
  own attack surface and a root requirement. bubblewrap is a setuid-less
  namespace builder, which is the right size.
- **Root.** The launcher drops capabilities and never runs as root. If the
  distro blocks unprivileged user namespaces, ship an AppArmor profile; do not
  ask the user for a password.
- **Environment inheritance.** A server gets the env in its manifest and nothing
  else — no `SSH_AUTH_SOCK`, no `DBUS_SESSION_BUS_ADDRESS`, no provider key.
- **Network by default.** `network: none`. `host` is an explicit, per-server
  choice shown on the consent card.
- **A promise of perfect isolation.** Kernel bugs exist. The claim is "no
  `$HOME`, no bus, no keychain, no network, no ptrace", each tested, not "safe".

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| Namespaces | bubblewrap | distro package (1.x) | `--unshare-all`, `--die-with-parent`, `--new-session`, explicit mounts. |
| Filesystem | Landlock ABI | kernel ≥ 5.13 (Ubuntu 22.04+) | Per-server rules: read-only system paths, one writable directory. |
| Syscalls | seccomp-BPF via `seccompiler` | `=0.5.0` | Deny-by-default allow-list; a new syscall fails closed. |
| Limits | `setrlimit` via `nix` | `=0.31.3` | Address space, file size, open files, CPU time, no core dumps. |
| Manifest | serde JSON | 1.0 | Auditable, diffable, no env inheritance. |
| Fingerprint | SHA-256 over command + args + resolved files | — | The identity shown before a third-party mutation. |

# File & Folder Layout
```
crates/sandbox/
  Cargo.toml
  src/main.rs       ← automatron-sandbox: verify manifest, apply limits, exec
  src/lib.rs        ← Sandbox::prepare(manifest) for mcp-host
  src/bwrap.rs      ← argv construction; no shell, no string concatenation
  src/landlock.rs   ← filesystem rules from the manifest
  src/seccomp.rs    ← syscall allow-list per server class
  src/manifest.rs   ← Manifest type, validation, fingerprint
  tests/            ← escape suite: ~/.ssh, socket, ptrace, fork bomb, mount,
                       unshare, keyctl, keyring
```

# Setup Sequence
1. Parse and validate the manifest: absolute command path, no shell, no `..` in
   mounts, `network` explicit, `paths` explicit.
2. Compute the fingerprint and refuse a server whose fingerprint changed since
   the user approved it.
3. Build the bubblewrap argv: `--unshare-all --die-with-parent --new-session`,
   read-only `/usr`, `/lib`, `/lib64`, `/etc/ssl`, tmpfs `/tmp`, no `$HOME`, no
   session bus, `--cap-drop ALL`, and only the manifest's mounts.
4. Inside the sandbox, apply Landlock, then the seccomp filter, then rlimits, then
   `exec`. Order matters: Landlock before seccomp, `exec` last.
5. Report readiness on the child's first JSON-RPC response. A child that exits or
   hangs during startup is `SandboxStartFailed` with the captured stderr.
6. Run the escape suite in CI; every case must fail with a typed error, not a
   timeout.

# Why this shape
- **The server is the untrusted part.** First-party servers are in-process and
  typed. A third-party server is arbitrary code with an MCP interface, so it gets
  the harshest boundary the product can ship without root.
- **bubblewrap plus Landlock plus seccomp is defence in depth.** Namespaces hide
  the host; Landlock narrows the filesystem; seccomp narrows the kernel surface.
  Any one alone is one bug away from an escape.
- **No env inheritance is the cheapest win.** Most real-world leaks are an
  inherited `SSH_AUTH_SOCK` or a session bus, not a kernel exploit.
- **The fingerprint is a consent primitive.** "This server changed since you
  approved it" must be visible before the next mutation, not discovered later.

# Connections
- **Consumes:** `server-manifest` from `mcp-host` registration.
- **Produces:** `sandboxed-server` — a child process whose stdio is the MCP
  transport, plus its fingerprint and health.

# Open Questions
None blocking. Ubuntu 24.04's unprivileged-userns restriction is a Gate 4
measurement; the AppArmor profile is the documented fallback, not a design
choice.

# Implementation Notes
- **No shell.** The launcher takes an argv vector. A manifest with `sh -c` is
  rejected at validation.
- **`--die-with-parent` is mandatory.** A crashed harness must not leave an
  orphan with a socket.
- **Stderr is captured, capped, and redacted.** Startup failures are shown to
  the user; a server that prints `$HOME` paths does not leak them into the UI
  beyond the redacted excerpt.
- **Seccomp profiles are per server class** (`network`, `filesystem`,
  `compute`). One universal allow-list is either too broad or breaks every
  server.
- **Landlock ABI is probed, not assumed.** An older kernel gets a clear
  `SandboxUnavailable` with the minimum version, never a silent downgrade.
