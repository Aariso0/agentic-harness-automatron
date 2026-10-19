# 🚀 Complete Setup Guide: Desktop AI Automation Engine

Welcome! This guide will walk you through setting up and running your local desktop automation system from scratch. Whether you are a novice or a seasoned developer, follow these steps carefully to configure your AI model, compile the virtual driver, and run secure automated desktop tasks.

---

## 📋 System Architecture Overview
The system consists of three main pillars:
1. **Ollama / Qwen 2.5 (0.5B):** A local, ultra-lightweight language model that reads your natural language commands and generates safe execution plans.
2. **The C Virtual Driver (`vdev`):** A compiled C binary that interacts directly with the Linux kernel (`uinput`) to securely simulate mouse and keyboard events.
3. **The Python Security Harness (`agent_harness.py`):** An orchestrator that talks to Ollama, parses JSON plans, and validates every action against a strict whitelist before sending them to the driver.

---

## Step 1: Install System Prerequisites
Open your terminal and ensure your Linux environment has the essential compiler and networking tools installed.

1. **Install Build Essentials and Python Pip:**
   ```bash
   sudo apt update
   sudo apt install -y build-essential python3 python3-pip git
   ```

2. **Install Python Requests Package:**
   ```bash
   pip3 install requests
   ```

3. **Install and Start Ollama:**
   * Download and install Ollama by visiting [ollama.com](https://ollama.com/).
   * Once installed, download the target small language model (`qwen2.5:0.5b`):
     ```bash
     ollama pull qwen2.5:0.5b
     ```
   * Ensure the Ollama background service is active and running:
     ```bash
     ollama serve
     ```
     *(Keep this running or make sure it's active in your background services).*

---

## Step 2: Set Up and Compile the Virtual Driver (`vdev`)
The system needs permission and capability to simulate hardware inputs on your Linux machine.

1. Place your C source file (`vdev_advanced.c`) into your project folder.
2. Compile the C code into an optimized executable named `vdev`:
   ```bash
   gcc -O2 vdev_advanced.c -o vdev
   ```
3. Grant executable permissions to the compiled binary:
   ```bash
   chmod +x vdev
   ```

---

## Step 3: Configure Linux Kernel Permissions
Because virtual input drivers interface directly with kernel-level hardware inputs (`uinput`), your system must load the module and permit user access.

1. Load the Linux `uinput` kernel module:
   ```bash
   sudo modprobe uinput
   ```
2. Grant read/write permissions to the virtual device interface:
   ```bash
   sudo chmod 666 /dev/uinput
   ```

---

## Step 4: Set Up the Python Agent Harness (`agent_harness.py`)
Ensure your Python orchestrator script (`agent_harness.py`) is located in the exact same folder as your compiled `vdev` binary. 

Your harness provides:
* **Input Whitelisting:** Strictly permits safe actions (like `move`, `click`, `type`, `combo3`, `delay`) and rejects unverified actions.
* **Security Guardrails:** Automatically blocks dangerous command strings (such as `rm -rf` or destructive scripts).
* **Process Isolation:** Runs subprocesses securely using `shell=False` to prevent any command injection vulnerabilities.

---

## Step 5: Test and Run Your System!
You are now ready to give your AI agent natural language tasks. 

Because the harness interacts with kernel-level input layers via `sudo`, run your script with `sudo` privileges to ensure seamless authentication:

```bash
sudo python3 agent_harness.py "open a new terminal and type uname -a"
```

### What Happens Behind the Scenes:
1. **Plan Generation:** Your query is sent to the local `qwen2.5:0.5b` model via Ollama.
2. **Validation:** The Python harness catches the JSON response, verifies that every argument counts match the whitelist, and checks for prohibited security patterns.
3. **Execution:** The harness invokes `sudo ./vdev`, simulating keys like `Ctrl+Alt+T` (`combo3`), pausing briefly to let windows focus (`delay`), and typing out your command safely!