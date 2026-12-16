import asyncio
import json
import math
import queue
import threading
import traceback

import numpy as np
import websockets

from tts import synth_stream, SR   # reuses what you already built

try:
    from kmodel.model import FrameBudgetError
except ImportError:
    # Fallback if the package path differs: treat any ValueError as a bad request.
    FrameBudgetError = ValueError

MIN_SPEED, MAX_SPEED = 0.5, 2.0
MAX_TEXT_CHARS = 5000          # tune for your hardware
MAX_MESSAGE_BYTES = 64 * 1024  # incoming messages only; audio going out is unaffected
DEFAULT_VOICE = "af_heart"

QUEUE_MAX = 8                  # max synthesized chunks waiting to be sent
POLL_S = 0.1                   # how often blocked queue calls re-check for cancellation
_DONE = object()               # sentinel: producer finished


class BadRequest(ValueError):
    """The client sent something we refuse to process."""


def parse_request(message):
    if isinstance(message, bytes):
        raise BadRequest("binary messages are not supported")

    try:
        data = json.loads(message)
    except json.JSONDecodeError:
        data = {"text": message}
    if not isinstance(data, dict):      # e.g. the message was "5" or "[1,2]"
        data = {"text": message}

    text = data.get("text", "")
    voice = data.get("voice", DEFAULT_VOICE)
    speed = data.get("speed", 1.0)

    if not isinstance(text, str):
        raise BadRequest("'text' must be a string")
    if not isinstance(voice, str) or not voice.strip():
        raise BadRequest("'voice' must be a non-empty string")
    # bool is a subclass of int, so exclude it explicitly
    if isinstance(speed, bool) or not isinstance(speed, (int, float)):
        raise BadRequest("'speed' must be a number")
    speed = float(speed)
    if not math.isfinite(speed) or not (MIN_SPEED <= speed <= MAX_SPEED):
        raise BadRequest(f"'speed' must be between {MIN_SPEED} and {MAX_SPEED}")
    if len(text) > MAX_TEXT_CHARS:
        raise BadRequest(f"'text' is too long (max {MAX_TEXT_CHARS} characters)")

    return text, voice.strip(), speed


async def send_error(websocket, code, message):
    # WebSocket has no HTTP status line, so the code goes inside the message
    await websocket.send(json.dumps({"event": "error", "code": code, "message": message}))


def put_cancellable(q, item, stop):
    """Put into a bounded queue, giving up if the request is cancelled.
    Returns True if the item was queued."""
    while not stop.is_set():
        try:
            q.put(item, timeout=POLL_S)
            return True
        except queue.Full:
            continue
    return False


def get_cancellable(q, stop):
    """Get from the queue, returning _DONE if the request is cancelled.
    Without the timeout, a thread blocked in q.get() would never exit."""
    while True:
        try:
            return q.get(timeout=POLL_S)
        except queue.Empty:
            if stop.is_set():
                return _DONE


def produce(q, stop, text, voice_name, speed):
    """Runs in a worker thread: synthesize and push chunks until done or cancelled."""
    gen = None
    try:
        gen = synth_stream(text, voice_name, speed)   # inside the try: it may raise on call
        for chunk in gen:
            if stop.is_set():          # checked between chunks (sentences)
                return
            if not put_cancellable(q, chunk, stop):
                return
    except Exception as e:             # hand the error to the async side
        put_cancellable(q, e, stop)
    finally:
        close = getattr(gen, "close", None)
        if close:
            close()                    # let the generator release its resources
        put_cancellable(q, _DONE, stop)

async def handle_client(websocket):
    print("Client connected")
    try:
        async for message in websocket:
            try:
                text, voice_name, speed = parse_request(message)
            except BadRequest as e:
                await send_error(websocket, 400, str(e))
                continue

            if not text.strip():
                # Nothing to say, but the client is waiting for a terminal event.
                await websocket.send(json.dumps({"event": "done"}))
                continue

            q = queue.Queue(maxsize=QUEUE_MAX)   # bounded: a slow client applies backpressure
            stop = threading.Event()             # set when this request ends for any reason
            threading.Thread(
                target=produce, args=(q, stop, text, voice_name, speed), daemon=True
            ).start()

            error = None
            try:
                while True:
                    item = await asyncio.to_thread(get_cancellable, q, stop)
                    if item is _DONE:
                        break
                    if isinstance(item, Exception):
                        error = item
                        break
                    await websocket.send(item.astype(np.float32).tobytes())
            finally:
                stop.set()   # runs on normal exit, error, disconnect and task cancellation

            if error is None:
                await websocket.send(json.dumps({"event": "done"}))
            elif isinstance(error, FrameBudgetError):
                await send_error(websocket, 400, str(error))
            else:
                traceback.print_exception(error)   # full detail stays on the server
                await send_error(websocket, 500, "internal error while synthesizing audio")
    except websockets.ConnectionClosed:
        print("Client disconnected")


async def main():
    async with websockets.serve(handle_client, "localhost", 8765, max_size=MAX_MESSAGE_BYTES):
        print("WebSocket TTS server running on ws://localhost:8765")
        await asyncio.Future()  # run forever

if __name__ == "__main__":
    asyncio.run(main())