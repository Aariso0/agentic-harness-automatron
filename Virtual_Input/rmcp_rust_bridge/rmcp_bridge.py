#!/usr/bin/env python3
"""
rmcp_bridge_daemon.py
High-Performance TCP Socket Listener Daemon translating RMCP packets to local vdev driver calls.
"""

import socket
import subprocess
import os

VDEV_BINARY_PATH = "./vdev"
SOCKET_HOST = "127.0.0.1"
SOCKET_PORT = 8888

class RMCPBridgeDaemon:
    def __init__(self, host: str = SOCKET_HOST, port: int = SOCKET_PORT):
        self.host = host
        self.port = port
        if not os.path.exists(VDEV_BINARY_PATH):
            raise FileNotFoundError(f"Binary missing: {VDEV_BINARY_PATH}. Compile vdev first!")

    def execute_vdev(self, action: str, args: list) -> bool:
        """Executes the C binary directly since the daemon runs with privileges."""
        sanitized_args = []
        for arg in args:
            arg_str = str(arg)
            if any(char in arg_str for char in [';', '&', '|', '>', '<', '`', '$', '\n', '\r']):
                return False
            sanitized_args.append(arg_str)

        cmd = [VDEV_BINARY_PATH, action] + sanitized_args
        try:
            res = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=2)
            if res.returncode != 0:
                print(f"vdev stderr: {res.stderr.decode('utf-8')}")
            return res.returncode == 0
        except Exception as e:
            print(f"❌ Subprocess error: {e}")
            return False

    def start(self):
        """Starts the persistent socket listener with strict validation."""
        server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        server.bind((self.host, self.port))
        server.listen(128)
        print(f"⚡ RMCP-to-VDev Socket Bridge Listening on {self.host}:{self.port}...")

        while True:
            client_sock, addr = server.accept()
            try:
                raw_data = client_sock.recv(1024).decode('utf-8').strip()
                if not raw_data:
                    client_sock.sendall(b"ERR\n")
                    continue

                # 1. Strict Format Check: Must contain colon OR be a valid zero-arg macro
                valid_zero_arg = {"press_ctrl_alt_t", "press_ctrl_n", "press_ctrl_s", "press_ctrl_shift_p"}
                if ":" not in raw_data and raw_data not in valid_zero_arg:
                    client_sock.sendall(b"ERR\n")
                    continue

                # 2. Parse Action and Arguments
                parts = raw_data.split(":", 1)
                action = parts[0].strip()
                args_str = parts[1] if len(parts) > 1 else ""
                args = [arg.strip() for arg in args_str.split(",")] if args_str else []

                # 3. Strict Action Whitelist
                allowed_actions = {
                    "move", "click", "type", "key", "combo3", "delay",
                    "press_ctrl_alt_t", "press_ctrl_n", "press_ctrl_s", "press_ctrl_shift_p"
                }
                if action not in allowed_actions:
                    client_sock.sendall(b"ERR\n")
                    continue

                # 4. Security Injection Filter
                blocked = False
                for arg in args:
                    if any(char in arg for char in [';', '&', '|', '>', '<', '`', '$', '\n', '\r']):
                        blocked = True
                    if any(p in arg.lower() for p in ["rm -rf", "mkfs", "cat /etc"]):
                        blocked = True

                if blocked:
                    client_sock.sendall(b"ERR\n")
                    continue

                # 5. Execute
                success = self.execute_vdev(action, args)
                response = b"ACK\n" if success else b"ERR\n"
                client_sock.sendall(response)

            except Exception as e:
                print(f"⚠️ Socket handling error: {e}")
                client_sock.sendall(b"ERR\n")
            finally:
                client_sock.close()

if __name__ == "__main__":
    daemon = RMCPBridgeDaemon()
    daemon.start()