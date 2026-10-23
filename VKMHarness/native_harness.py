#!/usr/bin/env python3
"""
native_harness.py - Native API Tool-Calling Orchestrator
Uses native model tool schemas to eliminate text-to-JSON parsing bugs.
"""

import os
import sys
import time
import subprocess
import ollama  # Requires: pip install ollama

# --- Configuration ---
VDEV_BINARY_PATH = "./vdev"

class VDevExecutor:
    """Handles secure, validated execution of the compiled C virtual input binary."""
    
    def __init__(self, binary_path: str):
        self.binary_path = binary_path
        if not os.path.exists(self.binary_path):
            raise FileNotFoundError(f"Binary not found at {self.binary_path}. Compile vdev_advanced.c first!")

    def execute_action(self, action: str, args: list) -> str:
        """Validates and executes the C binary command directly."""
        # Basic security checks
        for arg in args:
            arg_str = str(arg)
            if any(char in arg_str for char in [';', '&', '|', '>', '<', '`', '$', '\n', '\r']):
                return f"SECURITY ABORT: Forbidden characters in argument: '{arg_str}'"

        if action == "type":
            text_payload = str(args[0]).lower()
            for pattern in ["rm -rf", "mkfs", "dd if=", ":(){ :|:& };:"]:
                if pattern in text_payload:
                    return f"CRITICAL SECURITY ABORT: Blocked pattern '{pattern}'"

        if action == "delay":
            secs = float(args[0]) if args else 0.5
            time.sleep(secs)
            return f"Waited {secs}s successfully."

        cmd = ["sudo", self.binary_path, action] + [str(arg) for arg in args]
        try:
            result = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=5, shell=False)
            if result.returncode == 0:
                return f"Successfully executed: {' '.join(cmd)}"
            else:
                return f"C Binary error: {result.stderr.strip()}"
        except Exception as e:
            return f"Exception during execution: {str(e)}"


# =========================================================================
# 🛠️ NATIVE PYTHON FUNCTION TOOLS (Passed directly to Ollama)
# =========================================================================

def mouse_move(x: int, y: int) -> str:
    """Move cursor to absolute screen coordinates (x, y)."""
    return ""

def mouse_click(button: int) -> str:
    """Click a mouse button at the current position. 1=Left, 2=Right, 3=Middle."""
    return ""

def type_text(text: str) -> str:
    """Types an exact string sequence of plain ASCII text."""
    return ""

def press_key(keycode: int) -> str:
    """Presses a single Linux input keycode (e.g. 28=ENTER, 1=ESC, 14=BACKSPACE)."""
    return ""

def combo3(mod1: int, mod2: int, key: int) -> str:
    """Executes a 3-key shortcut combination. Example: Ctrl+Alt+T = combo3(29, 56, 20)."""
    return ""

def delay(seconds: float) -> str:
    """Waits for the specified duration in seconds before the next action."""
    return ""

# Registry mapping tool names to actual functions/executor logic
TOOL_REGISTRY = {
    "mouse_move": mouse_move,
    "mouse_click": mouse_click,
    "type_text": type_text,
    "press_key": press_key,
    "combo3": combo3,
    "delay": delay
}


def run_native_agent(task_description: str, model_name: str = "qwen2.5:7b"):
    print(f"\n==================================================")
    print(f"🛡️ Native Tool-Calling Agent Harness")
    print(f"🧠 Target Model:    {model_name}")
    print(f"🎯 Task:            {task_description}")
    print(f"==================================================\n")

    executor = VDevExecutor(VDEV_BINARY_PATH)
    messages = [
        {
            "role": "system", 
            "content": "You are a precise Linux desktop input automation assistant. Use the provided tools to fulfill the user's task step by step."
        },
        {
            "role": "user", 
            "content": task_description
        }
    ]

    start_time = time.perf_counter()

    # Ollama automatically converts Python functions in 'tools' into native schemas
    print(f"[1/2] Querying model with native tools enabled...")
    response = ollama.chat(
        model=model_name,
        messages=messages,
        tools=[mouse_move, mouse_click, type_text, press_key, combo3, delay]
    )

    inference_duration = time.perf_counter() - start_time
    print(f"⏱️ Model Inference Window: {inference_duration:.3f}s\n")

    # Check if the model triggered native tool calls
    if not response.get("message", {}).get("tool_calls"):
        print(f"🤖 Model Response (No tools called): {response['message'].get('content', '')}")
        return

    print(f"[2/2] Executing native tool calls...")
    tool_calls = response["message"]["tool_calls"]
    
    execution_success = True
    for i, call in enumerate(tool_calls, 1):
        func_name = call["function"]["name"]
        args = call["function"]["arguments"]
        
        print(f"  👉 Tool Called: {func_name} with args: {args}")
        
        if func_name not in TOOL_REGISTRY:
            print(f"  ❌ Error: Unknown tool '{func_name}'")
            execution_success = False
            break

        # Map back to action name (e.g., 'type_text' -> 'type')
        action_map = {"type_text": "type", "press_key": "key"}
        actual_action = action_map.get(func_name, func_name)

        # Flatten arguments into list format expected by VDevExecutor
        arg_list = list(args.values())

        # Execute through security firewall and C binary
        result_msg = executor.execute_action(actual_action, arg_list)
        print(f"     ↳ {result_msg}")

        if "SECURITY" in result_msg or "error" in result_msg.lower():
            execution_success = False
            break

    total_duration = time.perf_counter() - start_time
    print(f"\n==================================================")
    if execution_success:
        print(f"✅ Native tool execution completed successfully.")
    else:
        print(f"⚠️ Execution terminated with safety/execution errors.")
    print(f"📊 Total Window: {total_duration:.3f}s")
    print(f"==================================================\n")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        print("Usage: python3 native_harness.py \"<task description>\"")
        sys.exit(1)
    
    # Recommended native tool-calling model (7B+ recommended for robust native tool use)
    run_native_agent(sys.argv[1], model_name="qwen2.5:7b")