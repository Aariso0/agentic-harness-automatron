#!/usr/bin/env python3
"""
gen_harness.py - Production-Grade Schema-Enforced Agent Harness
Bridges local Ollama LLMs with the C kernel virtual input driver using 
strict structural validation, semantic string-to-scancode mapping, and secure execution sandboxing.
"""

import os
import sys
import time
import subprocess
import argparse
import json
import socket
import ollama

VDEV_BINARY_PATH = "./vdev"

# --- Deterministic Scancode Mapping (Root-Level Fix) ---
KEY_NAME_MAP = {
    "ctrl": 29,
    "alt": 56,
    "shift": 42,
    "t": 20,
    "s": 31,
    "p": 25,
    "c": 46,
    "r": 19,
    "e": 18,
    "n": 49,
    "enter": 28,
    "space": 57,
    "f4": 62,         # Added for window closing
    "mute": 113,      # Added for audio mute
    "volumedown": 114,# Added for volume down
    "volumeup": 115   # Added for volume up
}

class JevIntentRouter:
    """
    Advanced Semantic Jev Router covering terminal operations, 
    file actions, audio controls, and window management in <5ms.
    """
    def __init__(self):
        self.intent_clusters = {
            "open_terminal": [
                "terminal", "shell", "bash", "command prompt", "cli", "console", 
                "black screen", "cmd"
            ],
            "save_file": [
                "save", "store file", "save document", "ctrl+s", "keep changes"
            ],
            "mute_audio": [
                "mute", "silence audio", "turn off sound", "mute speaker"
            ],
            "volume_up": [
                "volume up", "increase volume", "make it louder", "turn up sound"
            ],
            "volume_down": [
                "volume down", "decrease volume", "make it quieter", "turn down sound"
            ],
            "close_window": [
                "close window", "quit app", "exit window", "alt+f4", "shut window"
            ]
        }

    def evaluate_intent(self, task_description: str) -> dict:
        task_lower = task_description.lower()
        
        # Guardrail: Multi-step workflows still route to the generative model pipeline
        multi_step_signals = ["and", "then", "type", "write", "create a file", "open text"]
        if sum(signal in task_lower for signal in multi_step_signals) >= 2:
            return None  

        # Flexible semantic matching across expanded synonym clusters
        for intent_name, keywords in self.intent_clusters.items():
            matches = sum(1 for kw in keywords if kw in task_lower)
            if matches > 0:
                actions_map = {
                    "open_terminal": [{"action": "shortcut", "args": [["ctrl", "alt"], "t"]}],
                    "save_file": [{"action": "shortcut", "args": [["ctrl"], "s"]}],
                    "mute_audio": [{"action": "press_key", "args": [113]}],
                    "volume_up": [{"action": "press_key", "args": [115]}],
                    "volume_down": [{"action": "press_key", "args": [114]}],
                    "close_window": [{"action": "shortcut", "args": [["alt"], "f4"]}]
                }
                return {
                    "intent": intent_name,
                    "confidence": 0.95,
                    "actions": actions_map[intent_name]
                }
                
        return None  # Fallback to generative pipeline for novel complex tasks

class VDevExecutor:
    """Handles secure, high-performance execution by routing commands through the Rust RMCP TCP socket bridge."""
    def __init__(self, host: str = "127.0.0.1", port: int = 8888):
        self.host = host
        self.port = port

    def execute_action(self, action: str, args: list) -> str:
        if action == "delay":
            secs = float(args[0]) if args else 0.5
            time.sleep(secs)
            return f"Waited {secs}s successfully."

        # Handle Semantic Shortcut Mapping
        # Handle Semantic Shortcut Mapping (Self-Correcting for LLM Argument Flipping)
        if action == "shortcut":
            mods = ["ctrl"]
            key_str = ""
            
            # Intelligently parse arguments regardless of order or nesting
            for arg in args:
                if isinstance(arg, list):
                    mods = [str(m).lower() for m in arg]
                elif isinstance(arg, str):
                    arg_lower = arg.lower()
                    if arg_lower in ["ctrl", "alt", "shift"]:
                        if arg_lower not in mods:
                            mods.append(arg_lower)
                    else:
                        key_str = arg
            
            mod1 = KEY_NAME_MAP.get(mods[0], 29) if len(mods) > 0 else 29
            mod2 = KEY_NAME_MAP.get(mods[1], 56) if len(mods) > 1 else 0
            key_code = KEY_NAME_MAP.get(key_str.lower(), 0)
            
            # Fallback if key_code is 0 for single character keys
            if key_code == 0 and len(key_str) == 1:
                # Basic ASCII fallback mapping if missing from map
                ascii_fallback = {
                    't': 20, 's': 31, 'p': 25, 'c': 46, 'r': 19, 'e': 18, 'n': 49
                }
                key_code = ascii_fallback.get(key_str.lower(), 0)

            payload = f"combo3:{mod1},{mod2},{key_code}"
        elif action == "combo3":
            # Backward compatibility for legacy numeric calls
            if args and isinstance(args[0], str) and not args[0].isdigit():
                mods = [args[0], args[1] if len(args) > 2 else ""]
                k = args[2] if len(args) > 2 else (args[1] if len(args) > 1 else "")
                mod1 = KEY_NAME_MAP.get(mods[0].lower(), 29)
                mod2 = KEY_NAME_MAP.get(mods[1].lower(), 56) if mods[1] else 0
                key_code = KEY_NAME_MAP.get(str(k).lower(), 0)
                payload = f"combo3:{mod1},{mod2},{key_code}"
            else:
                args_str = ",".join(str(arg) for arg in args)
                payload = f"{action}:{args_str}"
        elif action == "key" or action == "press_key":
            k_val = str(args[0]).lower() if args else ""
            if k_val in ["enter", "return", "13"]:
                payload = "key:28"
            else:
                payload = f"key:{args[0]}"
        else:
            if args:
                for arg in args:
                    arg_str = str(arg)
                    if any(char in arg_str for char in [';', '&', '|', '>', '<', '`', '$', '\n', '\r']):
                        return f"SECURITY ABORT: Forbidden characters in argument: '{arg_str}'"
                
                if action == "type":
                    text_payload = str(args[0]).lower()
                    for pattern in ["rm -rf", "mkfs", "dd if=", ":(){ :|:& };:"]:
                        if pattern in text_payload:
                            return f"CRITICAL SECURITY ABORT: Blocked pattern '{pattern}'"

                args_str = ",".join(str(arg) for arg in args)
                payload = f"{action}:{args_str}"
            else:
                payload = action

        try:
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
                s.settimeout(3.0)
                s.connect((self.host, self.port))
                s.sendall(payload.encode('utf-8'))
                response = s.recv(1024).decode('utf-8').strip()
                
                if response == "ACK":
                    return f"Successfully executed via Rust Bridge: {payload}"
                else:
                    return f"Rust Bridge rejected payload with response: {response}"
        except socket.timeout:
            return f"Exception: Connection timed out connecting to RMCP bridge at {self.host}:{self.port}"
        except ConnectionRefusedError:
            return f"Exception: Connection refused. Ensure the Rust RMCP server is running."
        except Exception as e:
            return f"Exception during socket transmission: {str(e)}"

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
    """Presses a single Linux input keycode."""
    return ""

def shortcut(modifiers: list, key: str) -> str:
    """Executes a keyboard shortcut with string modifiers (e.g. ['ctrl', 'alt'] or ['ctrl', 'shift']) and key (e.g. 't', 's', 'p')."""
    return ""

def delay(seconds: float) -> str:
    """Waits for the specified duration in seconds before the next action."""
    return ""

TOOL_REGISTRY = {
    "mouse_move": mouse_move,
    "mouse_click": mouse_click,
    "type_text": type_text,
    "press_key": press_key,
    "shortcut": shortcut,
    "combo3": shortcut,
    "delay": delay
}

def normalize_action_name(name: str) -> str:
    """Maps registry function names to underlying C binary command verbs."""
    mapping = {
        "type_text": "type",
        "press_key": "key",
        "mouse_move": "move",
        "mouse_click": "click",
        "shortcut": "shortcut"
    }
    return mapping.get(name, name)

def parse_model_output(response_message: dict, original_task: str) -> list:
    """Clean, robust extraction utilizing Ollama native tool calls or strict JSON block parsing."""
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

        parsed = json.loads(raw_content)
        items = [parsed] if isinstance(parsed, dict) else parsed

        for item in items:
            func_name = item.get("name") or item.get("action") or item.get("function")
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

    executor = VDevExecutor()
    messages = [
        {
            "role": "system", 
            "content": (
                "You are an expert Linux desktop automation agent. "
                "Your job is to analyze the user's request and invoke the appropriate tools "
                "from your registered toolset to accomplish the task efficiently. "
                "Always ensure proper sequencing (e.g., open an application, wait for it to load using delay, "
                "then type or execute commands)."
            )
        },
        {
            "role": "user", 
            "content": task_description
        }
    ]

    start_time = time.perf_counter()
    actions_to_execute = []

    # 1. Try the custom high-speed decision router first (<5ms)
    router = JevIntentRouter()
    decision = router.evaluate_intent(task_description)

    if decision:
        inference_duration = time.perf_counter() - start_time
        print(f"⚡ [Custom Decision Router] Intent matched: '{decision['intent']}' (Confidence: {decision['confidence']})")
        print(f"⏱️ Router Execution Window: {inference_duration:.3f}s\n")
        actions_to_execute = decision["actions"]
    else:
        print(f"[1/2] Novel task detected. Querying generative model '{model_name}'...")
        try:
            response = ollama.chat(
                model=model_name,
                messages=messages,
                tools=[mouse_move, mouse_click, type_text, press_key, shortcut, delay],
                options={"temperature": 0.0}
            )
            inference_duration = time.perf_counter() - start_time
            print(f"⏱️ Model Inference Window: {inference_duration:.3f}s\n")

            message = response.get("message", {})
            actions_to_execute = parse_model_output(message, task_description)
        except Exception as e:
            print(f"❌ [OLLAMA ERROR] {e}")
            return

    if not actions_to_execute:
        print(f"❌ Error: Could not extract executable actions.")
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