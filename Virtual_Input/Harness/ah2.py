#!/usr/bin/env python3
"""
agent_harness.py - Production-Grade Model-Agnostic AI Orchestrator & Execution Engine
Supports Ollama, OpenAI, Google Gemini, Anthropic Claude, and custom providers.
"""

import os
import sys
import json
import re
import time
import subprocess
import requests
from typing import List, Dict, Any

# --- Configuration ---
VDEV_BINARY_PATH = "./vdev"

# --- Universal System Prompt ---

SYSTEM_PROMPT = """
You are a precise Linux desktop input automation assistant. 
Your task is to convert user natural language instructions into a strict JSON array of executable actions.
CRITICAL RULE: You MUST NEVER invent or use actions like "open", "launch", or "start". You can ONLY use actions from the supported list below!
CRITICAL SECURITY RULE: Never include newline characters (\\n or \\r) inside 'type' strings. To submit text or execute a command, use a separate 'key' action with keycode '28' (Enter).

Example for typing text and pressing enter:
[
  {"action": "type", "args": ["Hello World"]},
  {"action": "key", "args": ["28"]}
]

You MUST output ONLY a valid JSON array. Do not include markdown code fences, commentary, or extra text.

Supported Actions & Arguments format:
- [{"action": "move", "args": ["x", "y"]}]
- [{"action": "click", "args": ["button"]}]
- [{"action": "type", "args": ["string"]}]
- [{"action": "key", "args": ["keycode"]}]
- [{"action": "combo3", "args": ["mod1", "mod2", "key"]}]
- [{"action": "delay", "args": ["seconds"]}]
"""

SUPPORTED_ACTIONS = {
    "move": 2, "rel": 2, "click": 1, "drag": 4, 
    "scroll": 1, "type": 1, "key": 1, "combo2": 2, 
    "combo3": 3, "delay": 1
}

class VDevExecutor:
    """Handles secure, validated execution of the compiled C virtual input binary."""
    
    def __init__(self, binary_path: str):
        self.binary_path = binary_path
        if not os.path.exists(self.binary_path):
            raise FileNotFoundError(f"Binary not found at {self.binary_path}. Compile vdev_advanced.c first!")

    @staticmethod
    def validate_action(action_obj):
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
            
        for arg in args:
            arg_str = str(arg)
            if any(char in arg_str for char in [';', '&', '|', '>', '<', '`', '$', '\n', '\r']):
                return False, f"Security violation: Forbidden characters in argument: '{arg_str}'"

        if action_type == "type":
            text_payload = str(args[0]).lower()
            for pattern in ["rm -rf", "mkfs", "dd if=", ":(){ :|:& };:"]:
                if pattern in text_payload:
                    return False, f"CRITICAL SECURITY ABORT: Blocked pattern '{pattern}'"

        return True, ""

    def run_command(self, action, args):
        if action == "delay":
            secs = float(args[0]) if args else 0.5
            time.sleep(secs)
            print(f"  [DELAY] Waited {secs}s")
            return True

        cmd = ["sudo", self.binary_path, action] + [str(arg) for arg in args]
        try:
            result = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=5, shell=False)
            if result.returncode == 0:
                print(f"  [SUCCESS] Executed: {' '.join(cmd)}")
                return True
            else:
                print(f"  [ERROR] C Binary failed: {result.stderr.strip()}")
                return False
        except Exception as e:
            print(f"  [EXCEPTION] {e}")
            return False

# =========================================================================
# 🔌 UNIVERSAL MODEL PROVIDER INTERFACE
# =========================================================================

class BaseLLMProvider:
    """Abstract base class ensuring any model provider adheres to a unified execution contract."""
    def generate_plan(self, system_prompt: str, user_task: str) -> str:
        raise NotImplementedError

class OllamaProvider(BaseLLMProvider):
    """Local model provider (e.g., Qwen, Llama via Ollama)."""
    def __init__(self, endpoint: str, model: str):
        self.endpoint = endpoint
        self.model = model

    def generate_plan(self, system_prompt: str, user_task: str) -> str:
        payload = {
            "model": self.model,
            "messages": [
                {"role": "system", "content": system_prompt},
                {"role": "user", "content": user_task}
            ],
            "temperature": 0.1
        }
        response = requests.post(self.endpoint, json=payload, timeout=30)
        response.raise_for_status()
        return response.json()["choices"][0]["message"]["content"]

class GemmaProvider(BaseLLMProvider):
    """Provider for Google's Gemma series running locally via Ollama or vLLM."""
    def __init__(self, endpoint: str, model: str = "gemma2:2b"):
        self.endpoint = endpoint
        self.model = model

    def generate_plan(self, system_prompt: str, user_task: str) -> str:
        # Gemma models handle formatted prompt structures exceptionally well
        payload = {
            "model": self.model,
            "messages": [
                {"role": "system", "content": system_prompt},
                {"role": "user", "content": user_task}
            ],
            "temperature": 0.1
        }
        response = requests.post(self.endpoint, json=payload, timeout=30)
        response.raise_for_status()
        return response.json()["choices"][0]["message"]["content"]


class DeepSeekReasoningProvider(BaseLLMProvider):
    """
    Provider for DeepSeek-R1-Distill models. 
    Handles reasoning blocks (<think>...</think>) and extracts the final JSON payload.
    """
    def __init__(self, endpoint: str, model: str = "deepseek-r1:1.5b"):
        self.endpoint = endpoint
        self.model = model

    def generate_plan(self, system_prompt: str, user_task: str) -> str:
        payload = {
            "model": self.model,
            "messages": [
                {"role": "system", "content": system_prompt},
                {"role": "user", "content": user_task}
            ],
            "temperature": 0.2
        }
        response = requests.post(self.endpoint, json=payload, timeout=60)
        response.raise_for_status()
        raw_output = response.json()["choices"][0]["message"]["content"]
        
        # Strip out <think>...</think> reasoning tags if the model outputs them, 
        # leaving only the final clean JSON plan for the harness.
        cleaned_output = re.sub(r'<think>.*?</think>', '', raw_output, flags=re.DOTALL).strip()
        return cleaned_output


class VisionMultimodalProvider(BaseLLMProvider):
    """
    Provider for Vision-Language Models (e.g., qwen2.5-vl) 
    that take both a text task and a screen screenshot image path.
    """
    def __init__(self, endpoint: str, model: str = "qwen2.5-vl:3b", image_path: str = None):
        self.endpoint = endpoint
        self.model = model
        self.image_path = image_path  # Path to desktop screenshot if captured

    def generate_plan(self, system_prompt: str, user_task: str) -> str:
        import base64
        
        # Optional image encoding if a screenshot is provided for visual context
        images_payload = []
        if self.image_path and os.path.exists(self.image_path):
            with open(self.image_path, "rb") as img_file:
                encoded_img = base64.b64encode(img_file.read()).decode("utf-8")
                images_payload.append(encoded_img)

        payload = {
            "model": self.model,
            "messages": [
                {"role": "system", "content": system_prompt},
                {
                    "role": "user", 
                    "content": user_task,
                    "images": images_payload if images_payload else undefined
                }
            ],
            "temperature": 0.1
        }
        # Clean up undefined if images_payload is empty
        if "images" in payload["messages"][1] and not payload["messages"][1]["images"]:
            del payload["messages"][1]["images"]

        response = requests.post(self.endpoint, json=payload, timeout=45)
        response.raise_for_status()
        return response.json()["choices"][0]["message"]["content"]

# ==========================================
# 🛡️ UNIVERSAL AGENT HARNESS CORE
# ==========================================
class UniversalAgentHarness:
    def __init__(self, provider: BaseLLMProvider, binary_path: str):
        self.provider = provider
        self.executor = VDevExecutor(binary_path)

    @staticmethod
    def extract_json_plan(raw_text: str) -> List[Dict[str, Any]]:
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

    def run_task(self, user_goal: str):
        # Start tracking total wall-clock execution time
        total_start_time = time.perf_counter()

        # Dynamically identify provider class name and model name
        provider_name = self.provider.__class__.__name__
        model_name = getattr(self.provider, "model", "Unknown Model")

        print(f"\n==================================================")
        print(f"🛡️ Universal Secure Agent Harness (Telemetry Enabled)")
        print(f"🤖 Active Provider: {provider_name}")
        print(f"🧠 Target Model:    {model_name}")
        print(f"🎯 Task:            {user_goal}")
        print(f"==================================================\n")

        print(f"[1/2] Requesting plan from {model_name}...")
        api_start_time = time.perf_counter()
        try:
            raw_output = self.provider.generate_plan(SYSTEM_PROMPT, user_goal)
            api_duration = time.perf_counter() - api_start_time
            print(f"\n[Raw Model Output] (Fetched in {api_duration:.3f}s):\n{raw_output}\n")
        except Exception as e:
            print(f"❌ [API ERROR] Provider failure: {e}")
            return

        plan = self.extract_json_plan(raw_output)
        if not plan:
            print("❌ [ABORT] Could not extract a valid JSON action plan.")
            return

        print(f"[2/2] Validating and executing {len(plan)} action(s)...")
        
        execution_success = True
        for i, step in enumerate(plan, 1):
            is_valid, err_msg = self.executor.validate_action(step)
            if not is_valid:
                print(f"  [SECURITY ABORT] Step {i} failed validation: {err_msg}")
                execution_success = False
                break
            
            # Time individual step execution window
            step_start_time = time.perf_counter()
            success = self.executor.run_command(step["action"], step["args"])
            step_duration = time.perf_counter() - step_start_time

            if success:
                print(f"      ⏱️ [Step {i} Latency]: {step_duration:.3f}s")
            else:
                print(f"❌ Execution halted at step {i}.")
                execution_success = False
                break

        # Calculate total task duration
        total_duration = time.perf_counter() - total_start_time

        print(f"\n==================================================")
        if execution_success:
            print(f"✅ All actions executed successfully.")
        else:
            print(f"⚠️ Execution terminated with errors.")
        print(f"📊 Telemetry Summary:")
        print(f"   • Model Inference Window: {api_duration:.3f}s")
        print(f"   • Total Execution Window: {total_duration:.3f}s")
        print(f"==================================================\n")

def main():
    if len(sys.argv) < 2:
        print("Usage: python3 agent_harness.py \"<task description>\"")
        sys.exit(1)

    task = sys.argv[1]

    # --- CHOOSE YOUR PROVIDER DYNAMICALLY ---
    # =========================================================================
    # 🔄 HOT-SWAP ANY MODEL INSTANTLY BY CHANGING ONLY THIS INSTANTIATION BLOCK
    # =========================================================================
    
    # 1. Standard Local Qwen / Llama / Ollama
    active_provider = OllamaProvider(endpoint="http://localhost:11434/v1/chat/completions", model="qwen2.5:3b")
    # active_provider = OllamaProvider(endpoint="http://localhost:11434/v1/chat/completions", model="qwen2.5:0.5b-instruct")
    # active_provider = OllamaProvider(endpoint="http://localhost:11434/v1/chat/completions", model="smollm2:360m")
    # active_provider = OllamaProvider(endpoint="http://localhost:11434/v1/chat/completions", model="qwen2.5-coder:1.5b")

    # 2. Gemma Model Provider
    # active_provider = GemmaProvider(endpoint="http://localhost:11434/v1/chat/completions", model="gemma2:2b")

    # 3. DeepSeek Reasoning Provider (handles <think> tags automatically)
    # active_provider = DeepSeekReasoningProvider(endpoint="http://localhost:11434/v1/chat/completions", model="deepseek-r1:1.5b")

    # 4. Multimodal Vision Provider (passing a desktop screenshot for context)
    # active_provider = VisionMultimodalProvider(endpoint="http://localhost:11434/v1/chat/completions", model="qwen2.5-vl:3b", image_path="./screenshot.png")

    harness = UniversalAgentHarness(active_provider, VDEV_BINARY_PATH)
    harness.run_task(task)

if __name__ == "__main__":
    main()
