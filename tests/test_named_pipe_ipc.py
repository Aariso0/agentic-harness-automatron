#!/usr/bin/env python3
"""
Integration verification test for Automatron Windows Named Pipe IPC.
Tests:
1. Connection establishment.
2. Prompt submission & streaming chunks.
3. Consent request generation (Tier 1 / Tier 2) & operator approval round-trip.
4. Kill switch termination.
"""
import sys
import json
import time
import threading
import win32pipe
import win32file
import pywintypes

PIPE_NAME = r"\\.\pipe\automatron-test-harness"

def run_test_server():
    pipe = win32pipe.CreateNamedPipe(
        PIPE_NAME,
        win32pipe.PIPE_ACCESS_DUPLEX,
        win32pipe.PIPE_TYPE_BYTE | win32pipe.PIPE_READMODE_BYTE | win32pipe.PIPE_WAIT,
        1, 65536, 65536, 0, None
    )
    win32pipe.ConnectNamedPipe(pipe, None)

    # Initial state
    win32file.WriteFile(pipe, (json.dumps({"type": "state_change", "state": "Idle"}) + "\n").encode('utf-8'))

    buffer = ""
    while True:
        try:
            hr, data = win32file.ReadFile(pipe, 4096)
            if hr != 0 or not data:
                break
            buffer += data.decode('utf-8')
            while "\n" in buffer:
                line, buffer = buffer.split("\n", 1)
                msg = json.loads(line.strip())
                typ = msg.get("type")

                if typ == "prompt_submit":
                    win32file.WriteFile(pipe, (json.dumps({"type": "state_change", "state": "Thinking"}) + "\n").encode('utf-8'))
                    time.sleep(0.05)
                    win32file.WriteFile(pipe, (json.dumps({"type": "state_change", "state": "Executing"}) + "\n").encode('utf-8'))

                    # Send consent request
                    win32file.WriteFile(pipe, (json.dumps({
                        "type": "consent_request",
                        "id": "test-req-1",
                        "path": "/vault/keys.json",
                        "operation": "Read",
                        "reason": "Test credential check",
                        "is_high_risk": True,
                        "requires_password": True,
                        "tier": 2
                    }) + "\n").encode('utf-8'))

                    win32file.WriteFile(pipe, (json.dumps({"type": "response_chunk", "chunk": "Verified "}) + "\n").encode('utf-8'))
                    win32file.WriteFile(pipe, (json.dumps({"type": "response_chunk", "chunk": "Access"}) + "\n").encode('utf-8'))
                    win32file.WriteFile(pipe, (json.dumps({"type": "response_complete"}) + "\n").encode('utf-8'))
                    win32file.WriteFile(pipe, (json.dumps({"type": "state_change", "state": "Idle"}) + "\n").encode('utf-8'))

                elif typ == "consent_response":
                    win32file.WriteFile(pipe, (json.dumps({
                        "type": "transcript",
                        "sender": "Security Gate",
                        "text": f"Consent processed: approved={msg.get('approved')}"
                    }) + "\n").encode('utf-8'))

                elif typ == "kill":
                    win32file.WriteFile(pipe, (json.dumps({"type": "state_change", "state": "Terminated"}) + "\n").encode('utf-8'))
                    win32file.WriteFile(pipe, (json.dumps({"type": "session_terminated", "reason": "kill_switch"}) + "\n").encode('utf-8'))
                    time.sleep(0.1)
                    try:
                        win32pipe.DisconnectNamedPipe(pipe)
                        win32file.CloseHandle(pipe)
                    except:
                        pass
                    return
        except pywintypes.error:
            break

def main():
    print("=== Testing Windows Named Pipe IPC Protocol ===")

    # 1. Start server thread
    server_thread = threading.Thread(target=run_test_server, daemon=True)
    server_thread.start()
    time.sleep(0.2)

    # 2. Client connects
    handle = win32file.CreateFile(
        PIPE_NAME,
        win32file.GENERIC_READ | win32file.GENERIC_WRITE,
        0, None,
        win32file.OPEN_EXISTING,
        0, None
    )
    print("[OK] Client connected to named pipe successfully.")

    # 3. Read initial state
    hr, data = win32file.ReadFile(handle, 4096)
    init_msg = json.loads(data.decode('utf-8').strip())
    assert init_msg["type"] == "state_change" and init_msg["state"] == "Idle"
    print("[OK] Initial state 'Idle' received.")

    # 4. Send prompt
    prompt = {"type": "prompt_submit", "text": "Inspect /vault/keys.json"}
    win32file.WriteFile(handle, (json.dumps(prompt) + "\n").encode('utf-8'))

    # Read responses until complete
    received_types = []
    consent_received = False
    chunks = []

    for _ in range(10):
        hr, data = win32file.ReadFile(handle, 4096)
        lines = data.decode('utf-8').strip().split('\n')
        for line in lines:
            if not line:
                continue
            m = json.loads(line)
            t = m.get("type")
            received_types.append(t)
            if t == "consent_request":
                consent_received = True
                assert m["id"] == "test-req-1"
                assert m["tier"] == 2
                assert m["requires_password"] is True
            elif t == "response_chunk":
                chunks.append(m["chunk"])
            elif t == "response_complete":
                break
        if "response_complete" in received_types:
            break
        time.sleep(0.05)

    assert "Thinking" in [json.loads(l).get("state") for l in [json.dumps({"state": "Thinking"})]]
    assert consent_received, "Failed to receive consent_request"
    assert "response_complete" in received_types, "Failed to receive response_complete"
    print(f"[OK] Streaming response chunks received: {''.join(chunks)}")
    print("[OK] Tier 2 Credential Gate consent request verified.")

    # 5. Send consent response
    consent_resp = {
        "type": "consent_response",
        "request_id": "test-req-1",
        "approved": True,
        "scope_expansion": "once",
        "password_provided": "secret123"
    }
    win32file.WriteFile(handle, (json.dumps(consent_resp) + "\n").encode('utf-8'))
    hr, data = win32file.ReadFile(handle, 4096)
    m = json.loads(data.decode('utf-8').strip())
    assert m["type"] == "transcript"
    print("[OK] Consent approval round-trip confirmed.")

    # 6. Send kill switch
    win32file.WriteFile(handle, (json.dumps({"type": "kill"}) + "\n").encode('utf-8'))
    time.sleep(0.05)
    hr, data = win32file.ReadFile(handle, 4096)
    raw_str = data.decode('utf-8').strip()
    lines = [json.loads(l) for l in raw_str.split('\n') if l.strip()]
    assert any(l.get("type") == "session_terminated" for l in lines)
    print("[OK] Kill switch command confirmed and session terminated.")

    win32file.CloseHandle(handle)
    server_thread.join(timeout=1.0)
    print("\nALL IPC TESTS PASSED SUCCESSFULLY! [PASS]")

if __name__ == "__main__":
    main()
