import asyncio
import json
import queue
import threading

import numpy as np
import websockets

from tts import synth_stream, SR   # reuses what you already built

async def handle_client(websocket):
    print("Client connected")
    try:
        async for message in websocket:
            try:
                data = json.loads(message)
            except json.JSONDecodeError:
                data = {"text": message}

            text = data.get("text", "")
            voice_name = data.get("voice", "af_heart")
            speed = data.get("speed", 1.0)

            if not text.strip():
                continue

            q: "queue.Queue" = queue.Queue()

            def produce():
                try:
                    for chunk in synth_stream(text, voice_name, speed):
                        q.put(chunk)
                finally:
                    q.put(None)  # sentinel: done

            threading.Thread(target=produce, daemon=True).start()

            while True:
                chunk = await asyncio.to_thread(q.get)
                if chunk is None:
                    break
                await websocket.send(chunk.astype(np.float32).tobytes())

            await websocket.send(json.dumps({"event": "done"}))
    except websockets.ConnectionClosed:
        print("Client disconnected")

async def main():
    async with websockets.serve(handle_client, "localhost", 8765, max_size=None):
        print("WebSocket TTS server running on ws://localhost:8765")
        await asyncio.Future()  # run forever

if __name__ == "__main__":
    asyncio.run(main())