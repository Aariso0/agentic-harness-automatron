#!/usr/bin/env python3
"""
gen_harness.py - Production-Grade Schema-Enforced Agent Harness
Bridges local Ollama LLMs with the C kernel virtual input driver using 
strict structural validation and secure execution sandboxing.
"""

import os
import sys
import time
import subprocess
import argparse
import json
import ollama

VDEV_BINARY_PATH = "./vdev"

class VDevExecutor:
    """Handles secure, validated execution of the compiled C virtual input binary."""
    def __init__(self, binary_path: str):
        self.binary_path = binary_path
        if not os.path.exists(self.binary_path):
            raise FileNotFoundError(f"Binary not found at {self.binary_path}. Compile vdev first!")

    def execute_action(self, action: str, args: list) -> str:
        if not args:
            return f"ERROR: Action '{action}' received empty argument list."
            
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

# --- Define Python Tool Signatures for Ollama Schema Binding ---
def mouse_move(x: int, y: int) -> str:
    """Move cursor to absolute screen coordinates (x, y)."""
    return ""

def mouse_click(button: int) -> str:
    """Click a mouse button at current position. 1=Left, 2=Right, 3=Middle."""
    return ""

def type_text(text: str) -> str:
    """Types an exact string sequence of plain ASCII text."""
    return ""

def press_key(keycode: int) -> str:
    """Presses a single Linux input keycode (e.g. 28=ENTER, 1=ESC)."""
    return ""

def combo3(mod1: int, mod2: int, key: int) -> str:
    """Executes a 3-key shortcut combination. Example: Ctrl+Alt+T = combo3(29, 56, 20)."""
    return ""

def delay(seconds: float) -> str:
    """Waits for the specified duration in seconds before the next action."""
    return ""

TOOL_REGISTRY = {
    "mouse_move": mouse_move,
    "mouse_click": mouse_click,
    "type_text": type_text,
    "press_key": press_key,
    "combo3": combo3,
    "delay": delay
}

def normalize_action_name(name: str) -> str:
    """Maps registry function names to underlying C binary command verbs."""
    mapping = {
        "type_text": "type",
        "press_key": "key",
        "mouse_move": "move",
        "mouse_click": "click"
    }
    return mapping.get(name, name)

def parse_model_output(response_message: dict, original_task: str) -> list:
    """
    Clean, robust extraction utilizing Ollama native tool calls or 
    strict JSON block parsing without messy regex hacks.
    """
    actions = []

    # 1. Handle Native Tool Calls (Preferred & Most Reliable)
    if response_message.get("tool_calls"):
        for call in response_message["tool_calls"]:
            func_name = call["function"]["name"]
            args_dict = call["function"]["arguments"]
            resolved_action = normalize_action_name(func_name)
            arg_list = list(args_dict.values())
            actions.append({"action": resolved_action, "args": arg_list})
        return actions

    # 2. Handle Structured JSON Content Fallback
    raw_content = response_message.get("content", "").strip()
    try:
        # Strip markdown code blocks if present
        if "```json" in raw_content:
            raw_content = raw_content.split("```json")[1].split("```")[0].strip()
        elif "```" in raw_content:
            raw_content = raw_content.split("```")[1].split("```")[0].strip()

        parsed = json.loads(raw_content)
        
        items = []
        if isinstance(parsed, dict):
            # Check if it's a single direct tool object like {"type": "combo3", "mod1": 28, ...}
            direct_name = parsed.get("type") or parsed.get("action") or parsed.get("function")
            if isinstance(direct_name, str) and direct_name in TOOL_REGISTRY:
                # Extract remaining key-value pairs as parameters
                params = {k: v for k, v in parsed.items() if k not in ["type", "action", "function"]}
                items.append({"action": direct_name, "parameters": params})
            elif any(k in TOOL_REGISTRY for k in parsed.keys()):
                for tool_name, params in parsed.items():
                    if tool_name in TOOL_REGISTRY:
                        items.append({"action": tool_name, "parameters": params})
            else:
                items = parsed.get("actions", parsed.get("steps", [parsed]))
        elif isinstance(parsed, list):
            items = parsed
        else:
            items = [parsed]

        for item in items:
            func_name = item.get("name") or item.get("action") or item.get("function")
            if isinstance(func_name, dict):
                func_name = func_name.get("name") or func_name.get("function")
            
            params = item.get("parameters") or item.get("args") or item.get("arguments") or {}
            
            if func_name and func_name in TOOL_REGISTRY:
                resolved_action = normalize_action_name(func_name)
                arg_list = list(params.values()) if isinstance(params, dict) else [params]
                actions.append({"action": resolved_action, "args": arg_list})
    except Exception as e:
        print(f"DEBUG JSON Parse Error: {e}")

    return actions

def run_production_agent(task_description: str, model_name: str):
    print(f"\n==================================================")
    print(f"🛡️ Production-Grade Schema-Enforced Agent Harness")
    print(f"🧠 Target Model:    {model_name}")
    print(f"🎯 Task:            {task_description}")
    print(f"==================================================\n")

    executor = VDevExecutor(VDEV_BINARY_PATH)
    messages = [
        {
            "role": "system", 
            "content": (
                "You are an expert Linux desktop automation agent. "
                "Your job is to translate user tasks into a sequence of atomic tool calls. "
                "Available tools: mouse_move(x, y), mouse_click(button), type_text(text), "
                "press_key(keycode), combo3(mod1, mod2, key), delay(seconds). "
                "CRITICAL RULES: "
                "- For 'enter', use press_key with keycode 28. "
                "- Return a clean JSON dictionary mapping each tool name to its parameters. "
                "- Never invent custom tools or guess keycode numbers."
            )
        },
        {
            "role": "user", 
            "content": task_description
        }
    ]

    start_time = time.perf_counter()

    print(f"[1/2] Querying model '{model_name}' with strict tool schema...")
    try:
        response = ollama.chat(
            model=model_name,
            messages=messages,
            tools=[mouse_move, mouse_click, type_text, press_key, combo3, delay],
            options={"temperature": 0.0}  # Zero temperature for deterministic, reliable output
        )
    except Exception as e:
        print(f"❌ [OLLAMA ERROR] {e}")
        return

    inference_duration = time.perf_counter() - start_time
    print(f"⏱️ Model Inference Window: {inference_duration:.3f}s\n")

    message = response.get("message", {})
    actions_to_execute = parse_model_output(message, task_description)

    if not actions_to_execute:
        print(f"❌ Error: Could not extract executable actions from model response:\n{message.get('content', '')}")
        return

    print(f"[2/2] Executing {len(actions_to_execute)} validated action(s)...")
    execution_success = True
    
    for action_obj in actions_to_execute:
        action_type = action_obj["action"]
        args = action_obj["args"]
        
        print(f"  👉 Action: {action_type} with args: {args}")
        result_msg = executor.execute_action(action_type, args)
        print(f"     ↳ {result_msg}")

        if "SECURITY" in result_msg or "error" in result_msg.lower():
            execution_success = False
            break

    total_duration = time.perf_counter() - start_time
    print(f"\n==================================================")
    if execution_success:
        print(f"✅ Production execution completed successfully.")
    else:
        print(f"⚠️ Execution terminated with safety/execution errors.")
    print(f"📊 Total Window: {total_duration:.3f}s")
    print(f"==================================================\n")

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Production-Grade Agent Harness")
    parser.add_argument("task", type=str, help="Natural language task description")
    parser.add_argument("--model", type=str, default="granite3-dense:2b", help="Ollama model name")
    
    args = parser.parse_args()
    run_production_agent(args.task, model_name=args.model)