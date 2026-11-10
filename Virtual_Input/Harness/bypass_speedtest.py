# test_pipeline_speed.py
import time
from gen_harness import VDevExecutor

executor = VDevExecutor()

# Simulate pre-parsed AI actions directly hitting your Rust/C stack
test_payloads = [
    ("shortcut", [["ctrl", "alt"], "t"]),
    ("delay", [0.5]),
    ("type", ["SGSITS AI Project Evaluation"]),
]

print("🚀 Testing raw subsystem execution speed (Bypassing LLM)...")
start = time.perf_counter()

for action, args in test_payloads:
    t0 = time.perf_counter()
    res = executor.execute_action(action, args)
    t1 = time.perf_counter()
    print(f"  ⚡ Action [{action}] executed in {(t1 - t0)*1000:.2f}ms ➔ {res}")

total = time.perf_counter() - start
print(f"\n✅ Total Subsystem Pipeline Execution Time: {total*1000:.2f}ms")