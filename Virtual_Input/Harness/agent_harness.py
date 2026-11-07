import os
import sys
import json
import re
import time
import subprocess
import requests
from typing import List, Dict, Any

# --- Configuration for Local Small Model ---
OLLAMA_ENDPOINT = "http://localhost:11434/v1/chat/completions"
MODEL_NAME = "qwen2.5:0.5b"       
VDEV_BINARY_PATH = "./vdev"        

# --- System Prompt Optimized for 0.5B Model ---
SYSTEM_PROMPT = """You are a desktop input execution assistant. You control mouse and keyboard using the `vdev` tool.

Given a user task, reply ONLY with a JSON list of commands to execute.

Available Commands:
- {"action": "type", "args": ["<text string>"]}
- {"action": "key", "args": ["<keycode>"]}         (28=Enter, 15=Tab, 1=Esc, 14=Backspace, 57=Space)
- {"action": "delay", "args": ["<seconds>"]}      (e.g., ["0.3"] for quick window focus)
- {"action": "combo3", "args": ["<m1>", "<m2>", "<k>"]} (e.g., ["29", "56", "20"] = Ctrl+Alt+T)

CRITICAL RULE:
Add a brief delay of "0.5" seconds after opening a terminal (combo3) before typing.

Example Task: "Open terminal and type uname -a"
Example Output:
[
  {"action": "combo3", "args": ["29", "56", "20"]},
  {"action": "delay", "args": ["0.3"]},
  {"action": "type", "args": ["uname -a"]},
  {"action": "key", "args": ["28"]}
]
"""

class VDevExecutor:
    """Executes vdev_advanced C binary commands safely via subprocess."""
    
    def __init__(self, binary_path: str):
        self.binary_path = binary_path
        if not os.path.exists(self.binary_path):
            raise FileNotFoundError(f"Binary not found at {self.binary_path}. Compile vdev_advanced.c first!")[cite: 1]

    def run(self, action: str, args: List[str]) -> str:
        if action == "delay":
            secs = float(args[0]) if args else 0.5
            time.sleep(secs)
            return f"Success: delayed {secs}s"

        cmd = ["sudo", self.binary_path, action] + [str(a) for a in args]
        print(f"  [EXEC] Running: {' '.join(cmd)}")
        try:
            # Added stdout/stderr pipe optimizations to prevent subprocess hang
            process = subprocess.Popen(
                cmd,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True
            )
            stdout, stderr = process.communicate(timeout=5)
            
            # Reduce window delay buffer from 1.0s down to 0.3s for speed
            if action == "combo3":
                time.sleep(0.3)
                
            if process.returncode == 0:
                return f"Success: {action} {' '.join(args)}"
            else:
                return f"Error ({process.returncode}): {stderr.strip()}"
        except subprocess.TimeoutExpired:
            process.kill()
            return f"Execution Timed Out on action: {action}"
        except Exception as e:
            return f"Execution Failed: {str(e)}"

class SmallModelHarness:
    """Agent Harness optimized for ultra-lightweight models (qwen2.5:0.5b)."""
    
    def __init__(self, model_name: str, endpoint: str, binary_path: str):
        self.model_name = model_name
        self.endpoint = endpoint
        self.executor = VDevExecutor(binary_path)

    def _extract_json_commands(self, text: str) -> List[Dict[str, Any]]:
        """Extracts JSON command array from model output."""
        match = re.search(r'\[\s*\{.*\}\s*\]', text, re.DOTALL)
        if match:
            try:
                return json.loads(match.group(0))
            except json.JSONDecodeError:
                pass
        
        matches = re.findall(r'\{\s*"action":\s*"[^"]+",\s*"args":\s*\[[^\]]*\]\s*\}', text)
        commands = []
        for m in matches:
            try:
                commands.append(json.loads(m))
            except json.JSONDecodeError:
                continue
        return commands

    def run_task(self, user_goal: str):
        print(f"\n==================================================")
        print(f"🤖 Agent Target Model: {self.model_name}")
        print(f"🎯 Task: {user_goal}")
        print(f"==================================================\n")

        messages = [
            {"role": "system", "content": SYSTEM_PROMPT},
            {"role": "user", "content": f"Task: {user_goal}"}
        ]

        payload = {
            "model": self.model_name,
            "messages": messages,
            "temperature": 0.0,
        }

        print("[1/2] Requesting plan from qwen2.5:0.5b...")

        try:
            response = requests.post(self.endpoint, json=payload, timeout=30)
            response.raise_for_status()
            raw_response = response.json()["choices"][0]["message"]["content"]
            print(f"\n[Raw Model Output]:\n{raw_response}\n")
        except Exception as e:
            print(f"❌ Failed to reach Ollama endpoint: {e}")
            return

        commands = self._extract_json_commands(raw_response)

        if not commands:
            print("⚠️ No valid JSON command structure could be parsed from model output.")
            return

        print(f"[2/2] Executing {len(commands)} extracted command(s)...")
        for idx, cmd in enumerate(commands, start=1):
            action = cmd.get("action")
            args = cmd.get("args", [])
            if action:
                res = self.executor.run(action, args)
                print(f"     Step {idx}: {res}")

        print("\n✅ Execution completed.")

if __name__ == "__main__":
    if len(sys.argv) < 2:
        print("Usage: python3 agent_harness.py \"<Goal for the AI agent>\"")
        sys.exit(1)

    user_task = sys.argv[1]
    agent = SmallModelHarness(MODEL_NAME, OLLAMA_ENDPOINT, VDEV_BINARY_PATH)
    agent.run_task(user_task)