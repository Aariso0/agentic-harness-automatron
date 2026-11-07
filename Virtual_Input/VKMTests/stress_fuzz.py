import socket

HOST = "127.0.0.1"
PORT = 8888

fuzz_payloads = [
    "rm -rf /",                               # Malicious shell command
    "combo3:29,56,20; cat /etc/passwd",       # Command injection attempt
    "unknown_action:1,2,3",                    # Invalid action
    "type:hello world with spaces && echo hack",# Injection via type
    "CORRUPTED_PACKET_FORMAT_WITHOUT_COLON",  # Malformed syntax
    ""                                        # Empty payload
]

print(f"🛡️ Running Security Fuzz & Malformed Payload Test...")
for idx, payload in enumerate(fuzz_payloads, 1):
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
            s.connect((HOST, PORT))
            s.sendall((payload + "\n").encode('utf-8'))
            response = s.recv(1024).decode('utf-8').strip()
            print(f"   [Test {idx}] Payload: '{payload}' ➔ Daemon Response: {response}")
    except Exception as e:
        print(f"   [Test {idx}] Connection error: {e}")