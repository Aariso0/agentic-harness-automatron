#!/usr/bin/env python3
"""
gh.py - Stateful Pipelined Agent Harness (Fixed Action Deduplication & Memory)
"""

import os
import sys
import time
import subprocess
import argparse
import json
import ollama
import re

VDEV_BINARY_PATH = "./vdev"

class VDevExecutor:
    """Handles secure, validated execution of the compiled C virtual input binary."""
    def __init__(self, binary_path: str):
        self.binary_path = binary_path
        if not os.path.exists(self.binary_path):
            raise FileNotFoundError(f"Binary not found at {self.binary_path}. Compile vdev first!")

    def execute_action(self, action: str, args: list) -> str:
        if not args and action not in ["delay"]:
            return f"ERROR: Action '{action}' received empty argument list."
            
        sanitized_args = []
        for arg in args:
            arg_str = str(arg)
            
            # If it's typing text, strip accidental trailing newlines/carriage returns 
            # instead of crashing, since typing newline should use press_key(28) (Enter).
            if action == "type":
                arg_str = arg_str.replace('\n', '').replace('\r', '')

            if action != "type":
                if any(char in arg_str for char in [';', '&', '|', '>', '<', '`', '$', '\n', '\r', '(', ')']):
                    return f"SECURITY ABORT: Forbidden characters in argument: '{arg_str}'"
            else:
                if any(char in arg_str for char in [';', '&', '|', '>', '<', '`', '$']):
                    return f"SECURITY ABORT: Forbidden characters in text payload: '{arg_str}'"
                    
            sanitized_args.append(arg_str)

        if action == "type":
            text_payload = sanitized_args[0].lower()
            for pattern in ["rm -rf", "mkfs", "dd if=", ":(){ :|:& };:"]:
                if pattern in text_payload:
                    return f"CRITICAL SECURITY ABORT: Blocked pattern '{pattern}'"

        if action == "delay":
            try:
                secs = float(sanitized_args[0]) if sanitized_args else 0.5
            except ValueError:
                secs = 0.5
            time.sleep(secs)
            return f"Waited {secs}s successfully."

        cmd = ["sudo", self.binary_path, action] + sanitized_args
        try:
            result = subprocess.run(cmd, text=True, timeout=5, shell=False)
            if result.returncode == 0:
                return f"Successfully executed: {' '.join(cmd)}"
            else:
                return f"C Binary returned exit code {result.returncode}"
        except subprocess.TimeoutExpired:
            return "ERROR: C binary execution timed out."
        except Exception as e:
            return f"Exception during execution: {str(e)}"

# --- Tool Registry Definitions ---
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
    """Executes a 3-key shortcut combination. 
    Args:
        mod1: First modifier keycode (e.g. 29 for Left Ctrl)
        mod2: Second modifier keycode (e.g. 56 for Left Alt, or 0 if none)
        key: Target keycode (e.g. 20 for T, 31 for S, 28 for Enter)
    """
    return ""

def delay(seconds: float) -> str:
    """Waits for the specified duration in seconds before the next action."""
    return ""

def press_ctrl_alt_t() -> str:
    """Presses Ctrl + Alt + T to open a terminal."""
    return ""

def press_ctrl_n() -> str:
    """Presses Ctrl + N to create a new file in VS Code."""
    return ""

def press_ctrl_s() -> str:
    """Presses Ctrl + S to save the current file."""
    return ""

def press_ctrl_shift_p() -> str:
    """Presses Ctrl + Shift + P to open the VS Code command palette."""
    return ""

TOOL_REGISTRY = {
    "mouse_move": mouse_move,
    "mouse_click": mouse_click,
    "type_text": type_text,
    "press_key": press_key,
    "press_ctrl_alt_t": press_ctrl_alt_t,
    "press_ctrl_n": press_ctrl_n,
    "press_ctrl_s": press_ctrl_s,
    "press_ctrl_shift_p": press_ctrl_shift_p,
    "delay": delay
}

def normalize_action_name(name: str) -> str:
    mapping = {
        "type_text": "type",
        "press_key": "key",
        "mouse_move": "move",
        "mouse_click": "click"
    }
    return mapping.get(name, name)

import re

def parse_model_output(response_message: dict) -> list:
    actions = []
    if response_message.get("tool_calls"):
        for call in response_message["tool_calls"]:
            func_name = call["function"]["name"]
            args_dict = call["function"]["arguments"]
            resolved_action = normalize_action_name(func_name)
            arg_list = list(args_dict.values())
            actions.append({"action": resolved_action, "args": arg_list})
        return actions

    raw_content = response_message.get("content", "").strip()
    try:
        if "```json" in raw_content:
            raw_content = raw_content.split("```json")[1].split("```")[0].strip()
        elif "```" in raw_content:
            raw_content = raw_content.split("```")[1].split("```")[0].strip()

        # Clean up common LLM formatting errors and invisible characters
        raw_content = raw_content.replace("'", '"')
        raw_content = "".join(c for c in raw_content if ord(c) < 128 or c in "\n\r\t,{}[]\"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-_: .")
        
        # Auto-fix missing commas between adjacent JSON objects in a list: }{ -> },{
        raw_content = re.sub(r'\}\s*\{', '},{', raw_content)

        parsed = json.loads(raw_content)
    
        items = []
        if isinstance(parsed, dict):
            direct_name = parsed.get("type") or parsed.get("action") or parsed.get("function")
            if isinstance(direct_name, str) and direct_name in TOOL_REGISTRY:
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
        print(f"\n[DEBUG JSON Parse Error]: {e}")
        print(f"[DEBUG Raw Content was]: {raw_content}")

    return actions

def print_cli_header(task: str, model: str):
    print(f"\n╔══════════════════════════════════════════════════╗")
    print(f"║ 🛡️  STATEFUL PIPELINED AGENT HARNESS (PROD)      ║")
    print(f"╚══════════════════════════════════════════════════╝")
    print(f" 🧠 Target Model : {model}")
    print(f" 🎯 Master Task  : {task}")
    print(f"════════════════════════════════════════════════════\n")

def run_stateful_pipeline(task_description: str, model_name: str):
    print_cli_header(task_description, model_name)
    executor = VDevExecutor(VDEV_BINARY_PATH)

    completed_ledger = []
    block_number = 1
    total_actions_executed = 0
    overall_start = time.perf_counter()

    # Dynamic N-Block Execution Loop (No hardcoded ceilings)
    while True:
        print(f"\n📦 [Block {block_number}] Querying next unique action slice...")

        ledger_str = json.dumps(completed_ledger, indent=2) if completed_ledger else "None (This is the start of the task)"

        system_prompt = (
            "You are an expert Linux desktop automation agent. "
            "Your job is to break down the master task into progressive, non-overlapping blocks of AT MOST 3 TO 4 actions. "
            "CRITICAL: Stop generating actions after 3 or 4 items. Do not attempt the entire task in one block.\n"
            "Available tools and exact parameters:\n"
            "- mouse_move(x: int, y: int)\n"
            "- mouse_click(button: int) -> 1 for left, 2 for right\n"
            "- type_text(text: str)\n"
            "- press_key(keycode: int) -> Enter is 28, Esc is 1\n"
            "- combo3(mod1: int, mod2: int, key: int) -> Example Ctrl+Alt+T is combo3(29, 56, 20). Note: Ctrl=29, Alt=56, Shift=42, T=20, S=31, N=49\n"
            "- delay(seconds: float)\n\n"
            "CRITICAL RULES:\n"
            "1. Review the HISTORY OF ALREADY COMPLETED ACTIONS below. Do not repeat them.\n"
            "2. Output AT MOST 4 actions for this block.\n"
            "3. Always provide correct numeric arguments for tool calls.\n"
            "4. If the task is finished, output an empty JSON list []."
        )

        user_prompt = (
            f"Master Goal: {task_description}\n\n"
            f"History of Already Completed Actions:\n{ledger_str}\n\n"
            f"Provide ONLY the next unexecuted block of actions in strict JSON format."
        )

        messages = [
            {"role": "system", "content": system_prompt},
            {"role": "user", "content": user_prompt}
        ]

        t_inf_start = time.perf_counter()
        try:
            response = ollama.chat(
                model=model_name,
                messages=messages,
                tools=[
                    mouse_move, mouse_click, type_text, press_key, 
                    combo3, delay, press_ctrl_alt_t, press_ctrl_n, 
                    press_ctrl_s, press_ctrl_shift_p
                ],
                options={"temperature": 0.0}
            )
        except Exception as e:
            print(f"❌ [OLLAMA ERROR] {e}")
            break

        inf_duration = time.perf_counter() - t_inf_start
        print(f"   ⏱️ Model Inference: {inf_duration:.2f}s")

        message = response.get("message", {})
        actions = parse_model_output(message)

        # Dynamic Termination Condition 1: Model says we are done
        if not actions:
            print(f"   ✨ Task fully completed. Model returned zero further actions.")
            break

        print(f"   ⚙️ Executing Block {block_number} ({len(actions)} actions)...")
        block_success = True
        new_actions_in_block = 0

        for idx, act_obj in enumerate(actions, 1):
            action_type = act_obj["action"]
            args = act_obj["args"]
            
            action_signature = {"action": action_type, "args": args}
            
            # Prevent duplicate looping actions locally
            if action_signature in completed_ledger:
                print(f"      [Step {idx}] ⚠️ Warning: Model attempted to repeat already logged action {action_signature}. Skipping.")
                continue

            sys.stdout.write(f"      [Step {idx}/{len(actions)}] ➔ {action_type}({args}) ... ")
            sys.stdout.flush()
            
            result_msg = executor.execute_action(action_type, args)
            total_actions_executed += 1
            new_actions_in_block += 1

            completed_ledger.append(action_signature)

            if "SECURITY" in result_msg or "error" in result_msg.lower():
                print(f"❌ FAIL\n         ↳ {result_msg}")
                block_success = False
                break
            else:
                print(f"✅ OK")

        if not block_success:
            print(f"⚠️ Pipeline halted due to execution error.")
            break

        # Dynamic Termination Condition 2: Safety guard if model stalls and outputs zero *new* unique actions
        if new_actions_in_block == 0:
            print(f"   🛑 Safety Stop: Block generated no new unique actions. Terminating loop to prevent stagnation.")
            break

        block_number += 1
        time.sleep(0.2)

    total_duration = time.perf_counter() - overall_start
    print(f"\n════════════════════════════════════════════════════")
    print(f"✅ Stateful Pipeline Completed Successfully!")
    print(f"📊 Total Unique Actions Executed : {total_actions_executed}")
    print(f"⏱️ Total Wall-Clock Time  : {total_duration:.3f}s")
    print(f"════════════════════════════════════════════════════\n")

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Stateful Pipelined Agent Harness")
    parser.add_argument("task", type=str, help="Natural language task description")
    parser.add_argument("--model", type=str, default="qwen2.5:3b-instruct", help="Ollama model name")
    
    args = parser.parse_args()
    run_stateful_pipeline(args.task, model_name=args.model)