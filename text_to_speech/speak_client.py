import asyncio
import json
import numpy as np
import sounddevice as sd
import websockets

SR = 24000
SERVER_URI = "ws://localhost:8765"


class SpeakError(RuntimeError):
    """The server reported an error, or the connection ended before 'done'."""


def _play_blocking(audio, sr):
    """Runs in a worker thread: start playback and wait for it to finish."""
    sd.play(audio, sr)
    sd.wait()


async def _play(audio, sr=SR):
    """Play one chunk without blocking the event loop.
    Awaiting this before reading the next message keeps playback sequential."""
    try:
        await asyncio.to_thread(_play_blocking, audio, sr)
    except asyncio.CancelledError:
        sd.stop()   # cancelled mid-sentence: stop the sound, don't let it finish
        raise


async def _send_and_play(ws, text, voice, speed):
    await ws.send(json.dumps({"text": text, "voice": voice, "speed": speed}))
    async for message in ws:
        if isinstance(message, bytes):
            audio = np.frombuffer(message, dtype=np.float32)
            await _play(audio)
        else:
            data = json.loads(message)
            event = data.get("event")
            if event == "done":
                return
            if event == "error":
                raise SpeakError(f"server error {data.get('code')}: {data.get('message')}")
    # The loop ended without 'done': the server closed the connection mid-request.
    raise SpeakError("connection closed before the server finished")


async def speak(text, voice="af_heart", speed=1.0):
    """Sends text to the TTS server and plays the audio as it streams back."""
    async with websockets.connect(SERVER_URI, max_size=None) as ws:
        await _send_and_play(ws, text, voice, speed)


def speak_sync(text, voice="af_heart", speed=1.0):
    """Non-async wrapper, for agent frameworks that aren't async.
    Don't call this from inside a running event loop; use `await speak(...)` there."""
    asyncio.run(speak(text, voice, speed))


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