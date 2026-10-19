---
module: virtual-input
status: production-ready
consumes: [voice-transcription-text, gui-user-intent]
produces: [input-action-result]
last-updated: 2026-10-19
---

# What it does
Provides a secure, production-grade virtual mouse and keyboard execution engine for an autonomous desktop agent. It bridges high-level natural language instructions (translated from voice or GUI modules) with low-level Linux kernel input events via a compiled C `uinput` driver, backed by a local lightweight LLM orchestrator and strict security whitelisting.

# In Use
- [Ollama / Qwen 2.5 (0.5B)](https://ollama.com/) - Local ultra-lightweight language model used for deterministic, low-latency JSON action planning.
- [Linux uinput Subsystem](https://www.kernel.org/) - Kernel-level virtual device driver that injects synthetic mouse and keyboard hardware events.
- [Python Subprocess & Requests](https://www.python.org/) - Orchestration runtime managing secure communication, process isolation, and timeout safeguards.

### Security & License Audit
- **Execution Model**: Process isolation via `shell=False` combined with explicit command-line argument arrays to completely eliminate command injection vectors.
- **Privilege Management**: Executes via `sudo` invocation coupled with hardcoded static action whitelists and a destructive pattern blocklist (`rm -rf`, `mkfs`, etc.).

# Excluded
- **Arbitrary Shell Execution**: Direct shell execution (`os.system` or `shell=True`) is strictly prohibited to prevent unvalidated system commands from executing.
- **Unverified AI Tooling**: Unchecked model-generated tools (like raw `open` or `launch` verbs) are blocked by design through a strict parser whitelist.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| Core Orchestrator | Python | 3.10+ | Clean integration for HTTP API calls, regex parsing, and subprocess management. |
| Kernel Input Driver | C (`vdev_advanced.c`) | C11 | Direct interface with Linux `uinput` for zero-overhead, sub-millisecond virtual hardware events. |
| AI Planning Model | Qwen 2.5 (0.5B) via Ollama | Latest | Ultra-fast local model execution capable of outputting structured JSON action arrays. |

# File & Folder Layout
- `agent_harness.py` (or `ah.py`) - Main orchestrator; handles communication with Ollama, prompt engineering, JSON plan extraction, input safety validation, and process execution.
- `vdev_advanced.c` - Low-level C source code defining absolute/relative mouse positioning, typing translation maps, and key combinations (`combo2`, `combo3`).
- `vdev` - Compiled static/native binary invoked securely by the Python harness.

# Core Functions & Action Whitelist
The orchestrator strictly enforces a whitelist of supported actions and parameters. Any action outside this specification is aborted immediately:

| Action | Argument Count | Type / Format | Description |
|---|---|---|---|
| `move` | 2 | `[x, y]` (integers) | Absolute mouse cursor positioning bounded to screen limits. |
| `rel` | 2 | `[dx, dy]` (integers) | Relative mouse movement (universal X11/Wayland/TTY fallback). |
| `click` | 1 | `[button]` (integer: 1=Left, 2=Right, 3=Middle) | Instant mouse click event. |
| `drag` | 4 | `[x1, y1, x2, y2]` (integers) | Interpolated drag-and-drop sequence. |
| `scroll` | 1 | `[amount]` (integer) | Vertical wheel scroll. |
| `type` | 1 | `[string]` | Character-by-character string typing with automatic shift key management. |
| `key` | 1 | `[keycode]` (integer) | Press and release explicit Linux input keycodes (e.g., `28` for Enter). |
| `combo2` | 2 | `[mod, key]` (integers) | 2-key shortcut combinations (e.g., Ctrl+C). |
| `combo3` | 3 | `[mod1, mod2, key]` (integers) | 3-key shortcut combinations (e.g., Ctrl+Alt+T). |
| `delay` | 1 | `[seconds]` (float/int) | Pauses execution to allow window focus or UI rendering buffer. |

# Setup Sequence
1. Compile the C virtual driver:
   ```bash
   gcc -O2 vdev_advanced.c -o vdev