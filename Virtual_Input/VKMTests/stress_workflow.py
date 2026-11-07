import socket
import time

HOST = "127.0.0.1"
PORT = 8888

workflow = [
    ("press_ctrl_alt_t", []),
    ("delay", ["1.5"]),
    ("type", ["code ."]),
    ("press_key", ["28"]), # Enter
    ("delay", ["3.0"])
]

print(f"🚀 Executing End-to-End Socket Workflow Sequence...")
for action, args in workflow:
    arg_str = ",".join(args)
    payload = f"{action}:{arg_str}\n" if arg_str else f"{action}\n"
    
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.connect((HOST, PORT))
        s.sendall(payload.encode('utf-8'))
        resp = s.recv(1024).decode('utf-8').strip()
        print(f"   ➔ Sent {action}({args}) => Response: {resp}")
    
    if action == "delay":
        time.sleep(float(args[0]))
    else:
        time.sleep(0.2)

print(f"✨ Workflow simulation sequence finished successfully!")