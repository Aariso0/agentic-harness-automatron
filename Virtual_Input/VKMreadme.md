# 🖥️ Virtual_Input Module — Comprehensive Technical Documentation

Welcome to the **Virtual_Input** module repository! This subsystem forms the core hardware-level input emulation and control bridge of our agentic automation harness. It empowers autonomous AI agents and remote controllers to simulate precise keyboard, mouse, and multi-key combo actions directly at the Linux kernel level with microsecond-level latency and zero GIL constraints.

---

## 📑 Table of Contents
1. [Module Overview & Architecture](#-module-overview--architecture)
2. [Prerequisites & System Requirements](#-prerequisites--system-requirements)
3. [Comprehensive Directory & File Breakdown](#-comprehensive-directory--file-breakdown)
   - [1. Harness/ Folder](#1-harness-folder)
   - [2. rmcp_rust_bridge/ Folder](#2-rmcp_rust_bridge-folder)
   - [3. VKMTests/ Folder](#3-vkmtests-folder)
   - [4. Root-Level Files & Drivers](#4-root-level-files--drivers)
4. [Security & Hardening Design](#-security--hardening-design)
5. [Quick Start & Usage Guide](#-quick-start--usage-guide)

---

## 🚀 Module Overview & Architecture

When building autonomous desktop agents, traditional browser automation (like Selenium/Playwright) is limited to web browsers. **Virtual_Input** bridges the gap by interacting directly with the host Linux operating system through `/dev/uinput`. 

The architecture consists of a high-performance tiered pipeline:
1. **Agentic Harness Layer (`Harness/`):** Orchestrates multi-step agent automation workflows.
2. **Transport & Bridge Layer (`rmcp_rust_bridge/`):** A multi-threaded **Rust TCP socket daemon** featuring an **MPSC (Multi-Producer, Single-Consumer) command queue** that eliminates kernel lock contention and process-forking overhead.
3. **Kernel Driver Layer (`vdev`):** Compiled C binaries interfacing directly with the Linux kernel's virtual input subsystem (`/dev/uinput`).

---

## ⚙️ Prerequisites & System Requirements

* **Operating System:** Linux (Ubuntu/Debian recommended) with `/dev/uinput` kernel module enabled.
* **Rust Toolchain:** Stable Rust compiler and Cargo (`rustc` and `cargo`).
* **Python Environment:** Python 3.8+ with standard concurrency libraries.
* **Build Essentials:** `gcc`, `make`, and root (`sudo`) privileges for writing to kernel input interfaces.

---

## 📂 Comprehensive Directory & File Breakdown

### 1. `Harness/` Folder
*Orchestration and agent execution modules that manage high-level workflow loops and native input dispatching.*
* **`agent_harness.py` & `ah.py` / `AH.py`:** Core agent harness entry points that coordinate autonomous task execution, planning loops, and action sequencing.
* **`gen_harness.py` & `gh.py`:** Generative automation harnesses designed to dynamically generate and execute task sequences based on agent prompts.
* **`native_harness.py` & `native_harnessM.py`:** Low-level native input controller modules that interface directly with system drivers or socket bridges to emit keystrokes and mouse movements.
* **`learnings.md`:** Collaborative notes, experimental logs, and architectural insights gathered during the development of the harness.
* **`project_documentation.md`:** Comprehensive technical specification and design document outlining the project milestones and system specifications.

### 2. `rmcp_rust_bridge/` Folder
*The high-performance Rust-based socket server that accepts Remote Management and Control Protocol (RMCP) packets and serializes them against the kernel driver.*
* **`src/main.rs`:** The core multi-threaded Rust daemon. It listens on TCP port `8888`, validates/sanitizes incoming RMCP commands against strict whitelists, pushes them into an internal thread-safe MPSC queue, and executes them sequentially via a background worker thread.
* **`Cargo.toml` & `Cargo.lock`:** Rust package manifests managing dependencies, edition settings (`2021`), and workspace configuration.
* **`rmcp_bridge.py`:** The legacy Python-based socket bridge (kept for historical and benchmarking comparison before migrating to Rust to overcome the GIL).
* **`rmcp_to_vdev_bridge_integration_report.md`:** Detailed benchmark report documenting performance metrics, latency comparisons, and architecture migration notes.
* **`vdev`:** Compiled binary copy used locally by the Rust bridge during execution.
* **`target/`:** Cargo build output directory storing compiled release binaries (`target/release/rmcp_bridge`).

### 3. `VKMTests/` Folder
*A rigorous, high-intensity stress-testing, concurrency flooding, and fuzzing suite.*
* **`extreme_stress.py`:** The ultimate extreme stress testing script that spawns 50 concurrent threads firing 2,500 rapid-fire operations to evaluate throughput, p95 latency, and desktop stability.
* **`stress_burst.py`:** Tests burst-mode packet delivery to verify queue resilience under sudden traffic spikes.
* **`stress_concurrent.py`:** Benchmarks concurrent multi-client TCP socket connections against the Rust server.
* **`stress_fuzz.py`:** Adversarial fuzzing suite that bombards the server with 10KB oversized payloads, raw binary junk, integer overflows, and shell-injection attempts.
* **`stress_workflow.py`:** Simulates realistic multi-step agent automation workflows under load.
* **`test_all.sh`:** Bash automation script to execute the entire test suite sequentially with one command.

### 4. Root-Level Files & Drivers
* **`vdev`:** The primary compiled C binary for interacting with `/dev/uinput`.
* **`vdev_ad` & `vdev_ad.c`:** Advanced C driver source code and compiled binary featuring expanded input simulation capabilities (precise relative/absolute mouse movement, key combos, and typing macros).
* **`vdev_advanced.c`:** Enhanced C implementation providing robust error handling and multi-device management for kernel input nodes.
* **`requirements.txt`:** Lists Python dependencies required for testing scripts and harness utilities.
* **`VKMreadme.md`:** This comprehensive documentation file.
* **`.gitignore`:** Git exclusion rules for build artifacts, target directories, and temporary files.

---

## 🛡️ Security & Hardening Design

The `Virtual_Input` module incorporates strict input validation to prevent arbitrary code execution or system exploitation:
1. **Action Whitelisting:** Only permitted actions (`move`, `click`, `type`, `key`, `combo3`, `delay`, and macro shortcuts like `press_ctrl_alt_t`) are accepted.
2. **Strict Formatting:** Inputs must adhere strictly to `ACTION:ARGS` syntax or valid zero-argument macro names. Malformed packets immediately return `ERR`.
3. **Injection Scrubbing:** All arguments are scanned and sanitized against shell metacharacters (`;`, `&`, `|`, `>`, `<`, '`', `$`, `\n`, `\r`) and malicious patterns (`rm -rf`, `cat /etc`).

---

## ⚙️ Quick Start & Usage Guide

### 1. Compile the C Kernel Driver
Navigate to the root directory and compile `vdev`:
```bash
gcc vdev_advanced.c -o vdev
chmod +x vdev
```

### 2. Build the Rust RMCP Bridge
Navigate to the Rust bridge directory and build the release binary:
```bash
cd rmcp_rust_bridge/
cargo build --release
```

### 3. Launch the Daemon (Root Privileges Required)
Because `vdev` writes directly to `/dev/uinput`, run the compiled bridge with `sudo`:
```bash
sudo ./target/release/rmcp_bridge
```
*Expected Output:* `🦀 High-Performance Queued Rust RMCP Socket Bridge active on 127.0.0.1:8888`

### 4. Run the Test Suite
In a separate terminal, run the stress and fuzz testing suite:
```bash
python3 VKMTests/extreme_stress.py
```

---