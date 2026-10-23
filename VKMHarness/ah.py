#!/usr/bin/env python3
"""
agent_harness.py - Production-Grade Secure AI Orchestrator & Execution Engine
Bridges LLM instruction generation with low-level Linux kernel input events via ./vdev.
Designed with strict input whitelisting, type safety, and anti-injection defenses.
"""

import subprocess
import json
import re
import sys
import requests

# Configuration
OLLAMA_API_URL = "http://localhost:11434/v1/chat/completions"
TARGET_MODEL = "qwen2.5:0.5b"  
VDEV_BINARY = "./vdev"

# Explicit Whitelist of Supported VDev Actions & Argument Counts
SUPPORTED_ACTIONS = {
    "move": 2,      # x, y (integers)
    "rel": 2,       # dx, dy (integers)
    "click": 1,     # button (integer)
    "drag": 4,      # x1, y1, x2, y2 (integers)
    "scroll": 1,    # amount (integer)
    "type": 1,      # string
    "key": 1,       # keycode (integer)
    "combo2": 2,    # modifier, key (integers)
    "combo3": 3,    # mod1, mod2, key (integers)
    "delay": 1      # seconds (float/int)
}

SYSTEM_PROMPT = """
You are a precise Linux desktop input automation assistant. 
Your task is to convert user natural language instructions into a strict JSON array of executable actions.
CRITICAL RULE: You MUST NEVER invent or use actions like "open", "launch", or "start". You can ONLY use actions from the supported list below!

To open a terminal and type text, you MUST output a 3-step sequence:
[
  {"action": "combo3", "args": ["29", "56", "20"]},
  {"action": "delay", "args": ["1.0"]},
  {"action": "type", "args": ["Hello World"]}
]

You MUST output ONLY a valid JSON array. Do not include markdown code fences, commentary, or extra text.

Supported Actions & Arguments format:
- [{"action": "move", "args": ["x", "y"]}]
- [{"action": "click", "args": ["button"]}]
- [{"action": "type", "args": ["string"]}]
- [{"action": "key", "args": ["keycode"]}]
- [{"action": "combo3", "args": ["mod1", "mod2", "key"]}]  # e.g., Ctrl+Alt+T is ["29", "56", "20"]
- [{"action": "delay", "args": ["seconds"]}]
"""

class VDevExecutor:
    """Handles secure, validated execution of the compiled C virtual input binary."""
    
    @staticmethod
    def validate_action(action_obj):
        """Validates action structure, argument counts, and blocks destructive commands."""
        if not isinstance(action_obj, dict):
            return False, "Action item is not a dictionary."
        
        action_type = action_obj.get("action")
        args = action_obj.get("args")
        
        if action_type not in SUPPORTED_ACTIONS:
            return False, f"Unsupported action type: '{action_type}'"
            
        if not isinstance(args, list):
            return False, f"Arguments for '{action_type}' must be a list."
            
        expected_count = SUPPORTED_ACTIONS[action_type]
        if len(args) != expected_count:
            return False, f"Action '{action_type}' expects {expected_count} arg(s), got {len(args)}."
            
        # 1. Check for shell injection metacharacters
        for arg in args:
            arg_str = str(arg)
            if any(char in arg_str for char in [';', '&', '|', '>', '<', '`', '$', '\n', '\r']):
                return False, f"Security violation: Argument contains forbidden shell characters: '{arg_str}'"

        # 2. STRICT DESTRUCTIVE COMMAND BLACKLIST (Prevents rm -rf or similar wipes)
        if action_type == "type":
            text_payload = str(args[0]).lower()
            dangerous_patterns = ["rm -rf", "mkfs", "dd if=", ":(){ :|:& };:", "chmod -R 000 /"]
            for pattern in dangerous_patterns:
                if pattern in text_payload:
                    return False, f"CRITICAL SECURITY ABORT: Blocked potential destructive command pattern: '{pattern}'"

        return True, ""
    @classmethod
    def run_command(cls, action, args):
        """
        Invokes the compiled C binary via sudo subprocess securely.
        Uses shell=False with explicit list arguments to completely block command injection.
        """
        if action == "delay":
            import time
            try:
                time.sleep(float(args[0]))
                print(f"  [DELAY] Waited {args[0]}s")
                return True
            except ValueError:
                print(f"  [ERROR] Invalid delay argument: {args[0]}")
                return False

        cmd = ["sudo", VDEV_BINARY, action] + [str(arg) for arg in args]
        
        try:
            result = subprocess.run(
                cmd,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                timeout=5,
                shell=False  # CRITICAL: Ensures zero shell injection surface
            )
            if result.returncode == 0:
                print(f"  [SUCCESS] Executed: {' '.join(cmd)}")
                return True
            else:
                print(f"  [ERROR] C Binary failed ({result.returncode}): {result.stderr.strip()}")
                return False
        except subprocess.TimeoutExpired:
            print(f"  [TIMEOUT] Command execution timed out after 5s: {' '.join(cmd)}")
            return False
        except Exception as e:
            print(f"  [EXCEPTION] Subprocess failure: {e}")
            return False


class SmallModelHarness:
    """Communicates with local Ollama instance and parses structured plans safely."""
    
    def __init__(self, model=TARGET_MODEL):
        self.model = model

    def get_plan(self, task_description):
        payload = {
            "model": self.model,
            "messages": [
                {"role": "system", "content": SYSTEM_PROMPT},
                {"role": "user", "content": task_description}
            ],
            "temperature": 0.1
        }
        
        try:
            response = requests.post(OLLAMA_API_URL, json=payload, timeout=30)
            response.raise_for_status()
            content = response.json()["choices"][0]["message"]["content"]
            return content
        except Exception as e:
            print(f"[API ERROR] Failed to connect to Ollama endpoint: {e}")
            return None

    @staticmethod
    def extract_json_plan(raw_text):
        """Robustly extracts and cleans JSON arrays from model responses with fallback parsing."""
        if not raw_text:
            return []
            
        try:
            parsed = json.loads(raw_text.strip())
            if isinstance(parsed, list):
                return parsed
        except json.JSONDecodeError:
            pass

        match = re.search(r'\[\s*\{.*?\}\s*\]', raw_text, re.DOTALL)
        if match:
            try:
                parsed = json.loads(match.group(0))
                if isinstance(parsed, list):
                    return parsed
            except json.JSONDecodeError:
                pass
                
        return []


def main():
    if len(sys.argv) < 2:
        print("Usage: python3 agent_harness.py \"<task description>\"")
        sys.exit(1)

    task = sys.argv[1]
    print(f"\n==================================================")
    print(f"🛡️ Secure Agent Harness | Model: {TARGET_MODEL}")
    print(f"🎯 Task: {task}")
    print(f"==================================================\n")

    harness = SmallModelHarness()
    
    print("[1/2] Requesting plan from model...")
    raw_output = harness.get_plan(task)
    if not raw_output:
        print("❌ [ABORT] Model returned no response.")
        sys.exit(1)

    plan = harness.extract_json_plan(raw_output)
    if not plan:
        print("❌ [ABORT] Could not extract a valid JSON action plan safely from model output.")
        sys.exit(1)

    print(f"[2/2] Validating and executing {len(plan)} action(s) securely...")
    
    for i, step in enumerate(plan, 1):
        is_valid, err_msg = VDevExecutor.validate_action(step)
        if not is_valid:
            print(f"  [SECURITY ABORT] Invalid step {i}: {step} -> Reason: {err_msg}")
            sys.exit(1)
            
        action = step["action"]
        args = step["args"]
        success = VDevExecutor.run_command(action, args)
        if not success:
            print(f"❌ Execution halted at step {i}: {action} {args}")
            sys.exit(1)

    print("\n✅ All actions executed securely and successfully.")

if __name__ == "__main__":
    main()
