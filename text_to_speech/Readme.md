# Kokoro TTS WebSocket Server

A local, offline text-to-speech server built on [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M). It streams audio over a WebSocket sentence-by-sentence as it's generated, so playback starts before the full text has finished synthesizing.

## How it works

A client sends text to `server.py` over a WebSocket. The server splits the text into sentences, converts each one to phonemes (via misaki), then to audio (via the Kokoro model), and sends each sentence's audio back as a separate message as soon as it's ready. The client plays each chunk as it arrives.

```
Client ──{"text": ...}──► server.py ──► tts.py ──► kmodel/ + weights
Client ◄──audio chunk 1──┤                 (G2P → phonemes → audio)
Client ◄──audio chunk 2──┤
Client ◄──{"event":"done"}┘
```

## Project structure

```
.
├── server.py          # WebSocket server
├── speak_client.py    # Client library for talking to the server
├── tts.py             # Core TTS logic: G2P, model loading, synthesis
├── kmodel/            # Kokoro model code (copied from hexgrad/kokoro)
│   ├── __init__.py
│   ├── model.py
│   ├── modules.py
│   ├── istftnet.py
│   └── custom_stft.py
├── licenses/
│   ├── kokoro-LICENSE
│   └── misaki-LICENSE
└── .gitignore
```

## What each part does

### `server.py`
Runs in the background and stays running. It:
1. Loads the Kokoro model once at startup (via `tts.py`).
2. Listens on `ws://localhost:8765`.
3. For each incoming message (`{"text": ..., "voice": ..., "speed": ...}`), generates audio sentence-by-sentence using `synth_stream()` from `tts.py`. Generation runs in a background thread, so synthesizing the next sentence doesn't block sending the current one.
4. Sends each sentence's audio back as a binary message (raw `float32` PCM, 24 kHz, mono), then a final `{"event": "done"}` message.

### `speak_client.py`
A client library, not meant to be run directly. It provides:
- `speak(text, voice, speed)`: async. Opens a connection, sends text, plays audio as it arrives, closes the connection.
- `speak_sync(text, voice, speed)`: a plain, non-async wrapper around `speak()`.
- `SpeakSession`: keeps one connection open across multiple `say()` calls, so multi-sentence output pays for one WebSocket handshake instead of one per sentence.

### `tts.py`
The only file that touches the model directly:
- Builds the English G2P (text → phonemes) with misaki.
- Loads the Kokoro model from `kmodel/` using the weights in `vendor/Kokoro-82M/`.
- `get_voice(name)` loads and caches a voice file.
- `synth_stream(text, voice_name, speed)` is a generator that yields one audio array per sentence. This is what `server.py` calls.

### `kmodel/`
The Kokoro neural network code: text encoder, prosody predictor, and the iSTFTNet vocoder. Copied from the original `hexgrad/kokoro` repository.

### `licenses/`
License text for the redistributed Kokoro and misaki code.

## Requirements

- Python 3.12 (3.10–3.12 supported)
- Windows, macOS, or Linux (playback uses `winsound` on Windows and falls back to `sounddevice` elsewhere)
- About 1.5 GB of free disk space for the model weights and voices
- [Git LFS](https://git-lfs.com) (needed to download the weights)

## Setup

### 1. Install dependencies

```powershell
pip install --upgrade pip
pip install torch transformers loguru numpy soundfile websockets sounddevice "misaki[en]"
```

### 2. Create `vendor/` and download the model weights

The weights are not stored in this repo. `tts.py` expects them at `vendor/Kokoro-82M/`.

```powershell
mkdir vendor
cd vendor
git lfs install
git clone https://huggingface.co/hexgrad/Kokoro-82M
cd ..
```

This produces:

```
vendor/
└── Kokoro-82M/
    ├── config.json
    ├── kokoro-v1_0.pth
    └── voices/
        ├── af_heart.pt
        ├── am_adam.pt
        └── ...
```

## Usage

### 1. Start the server

```powershell
python server.py
```

The model loads once at startup, which takes a few seconds. Leave this terminal running.

### 2. Send it text

One-off call:

```python
import asyncio
from speak_client import speak

asyncio.run(speak("Hello, this is a test.", voice="af_heart", speed=1.0))
```

Multiple sentences over a single connection:

```python
import asyncio
from speak_client import SpeakSession

async def main():
    async with SpeakSession() as session:
        await session.say("This is the first sentence.")
        await session.say("This is the second sentence.")

asyncio.run(main())
```

From non-async code:

```python
from speak_client import speak_sync

speak_sync("Hello from a regular script.")
```

### Message protocol

For use from your own client:

| Direction | Type | Content |
|---|---|---|
| Client → Server | JSON text | `{"text": "...", "voice": "af_heart", "speed": 1.0}` |
| Server → Client | binary | Raw `float32` PCM audio, 24 kHz mono, one message per sentence |
| Server → Client | JSON text | `{"event": "done"}` after the last sentence |

### Voices

Any filename in `vendor/Kokoro-82M/voices/` (without `.pt`) can be passed as `voice`. American English voices start with `a` (e.g. `af_heart`, `am_adam`).

## Limitations

- English only. Phonemes come from misaki's built-in dictionaries, so rare names, typos, and slang may be skipped or mispronounced.
- The model accepts about 510 phoneme tokens per call. Text is split into sentences first, and a single sentence longer than about 500 phonemes is truncated.

## Licensing

| Component | License |
|---|---|
| Kokoro-82M weights | Apache 2.0 |
| `kmodel/` (copied Kokoro code) | Apache 2.0, see `licenses/kokoro-LICENSE` |
| misaki | Apache 2.0, see `licenses/misaki-LICENSE` |
| This project's own code | _(add your license here)_ |

## Troubleshooting

- **`FileNotFoundError` on `vendor/Kokoro-82M/...`**: the weights haven't been downloaded. Follow Setup step 2.
- **WebSocket connection refused**: `server.py` isn't running, or it crashed at startup. Check its terminal for a traceback.
- **`ModuleNotFoundError: No module named 'loguru'` or `'transformers'`**: install them with `pip install loguru transformers`.
- **Audio sounds garbled or at the wrong pitch**: the sample rate must be 24000 on both sides, and the client must decode with `dtype=np.float32`.
- **First run pauses briefly**: misaki may download a small spaCy model (`en_core_web_sm`) once. It's cached afterward.