import asyncio
import json
import numpy as np
import sounddevice as sd
import websockets

SR = 24000
SERVER_URI = "ws://localhost:8765"

async def speak(text, voice="af_heart", speed=1.0):
    """Sends text to the TTS server and plays the audio as it streams back."""
    async with websockets.connect(SERVER_URI, max_size=None) as ws:
        await ws.send(json.dumps({"text": text, "voice": voice, "speed": speed}))
        async for message in ws:
            if isinstance(message, bytes):
                audio = np.frombuffer(message, dtype=np.float32)
                sd.play(audio, SR)
                sd.wait()
            else:
                data = json.loads(message)
                if data.get("event") == "done":
                    break

def speak_sync(text, voice="af_heart", speed=1.0):
    """Non-async wrapper, for agent frameworks that aren't async."""
    asyncio.run(speak(text, voice, speed))
async def _send_and_play(ws, text, voice, speed):
    await ws.send(json.dumps({"text": text, "voice": voice, "speed": speed}))
    async for message in ws:
        if isinstance(message, bytes):
            audio = np.frombuffer(message, dtype=np.float32)
            sd.play(audio, SR)
            sd.wait()
        else:
            data = json.loads(message)
            if data.get("event") == "done":
                break

class SpeakSession:
    """Keeps one WebSocket connection open across multiple say() calls,
    so a multi-sentence reply only pays for one handshake, not one per sentence."""

    def __init__(self, uri=SERVER_URI):
        self.uri = uri
        self._ws = None

    async def __aenter__(self):
        self._ws = await websockets.connect(self.uri, max_size=None)
        return self

    async def __aexit__(self, *exc):
        await self._ws.close()

    async def say(self, text, voice="af_heart", speed=1.0):
        await _send_and_play(self._ws, text, voice, speed)