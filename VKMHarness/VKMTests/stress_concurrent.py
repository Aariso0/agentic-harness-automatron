import socket
import concurrent.futures
import time

HOST = "127.0.0.1"
PORT = 8888
CONCURRENT_CLIENTS = 10
COMMANDS_PER_CLIENT = 10

def client_worker(client_id):
    success = 0
    for j in range(COMMANDS_PER_CLIENT):
        try:
            with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
                s.connect((HOST, PORT))
                s.sendall(b"move:5,5\n")
                if s.recv(1024).decode('utf-8').strip() == "ACK":
                    success += 1
        except Exception:
            pass
    return success

print(f"⚡ Launching Concurrency Test: {CONCURRENT_CLIENTS} threads x {COMMANDS_PER_CLIENT} commands...")
start_time = time.perf_counter()

with concurrent.futures.ThreadPoolExecutor(max_workers=CONCURRENT_CLIENTS) as executor:
    futures = [executor.submit(client_worker, i) for i in range(CONCURRENT_CLIENTS)]
    results = [f.result() for f in futures]

duration = time.perf_counter() - start_time
total_success = sum(results)
total_ops = CONCURRENT_CLIENTS * COMMANDS_PER_CLIENT

print(f"📊 Concurrency Test Completed:")
print(f"   - Successful Operations: {total_success}/{total_ops}")
print(f"   - Total Wall-Clock Time: {duration:.3f}s")