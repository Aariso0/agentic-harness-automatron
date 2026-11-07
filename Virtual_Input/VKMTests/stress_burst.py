import socket
import time

HOST = "127.0.0.1"
PORT = 8888
TOTAL_REQUESTS = 50

print(f"🔥 Starting Burst Stress Test: Sending {TOTAL_REQUESTS} rapid commands...")
start_time = time.perf_counter()

success_count = 0
for i in range(TOTAL_REQUESTS):
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
            s.connect((HOST, PORT))
            # Send a harmless small movement or delay command
            payload = f"move:10,10\n"
            s.sendall(payload.encode('utf-8'))
            response = s.recv(1024).decode('utf-8').strip()
            if response == "ACK":
                success_count += 1
    except Exception as e:
        print(f"Request {i} failed: {e}")

duration = time.perf_counter() - start_time
print(f"📊 Burst Test Completed:")
print(f"   - Successful ACKs: {success_count}/{TOTAL_REQUESTS}")
print(f"   - Total Time: {duration:.3f}s")
print(f"   - Average Latency per Command: {(duration/TOTAL_REQUESTS)*1000:.2f}ms")