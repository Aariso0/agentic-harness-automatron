import re, sys, warnings, threading, queue
from pathlib import Path

warnings.filterwarnings("ignore")

import numpy as np
import torch
import soundfile as sf
from loguru import logger

logger.remove()
logger.add(sys.stderr, level="WARNING")   # hide the DEBUG spam

from kmodel import KModel
from misaki import en

HERE = Path(__file__).parent
BASE = HERE / "vendor" / "Kokoro-82M"
SR = 24000
MAX_PH = 500  # model limit is ~510 phoneme tokens

g2p = en.G2P(trf=False, british=False, fallback=None)
model = KModel(
    repo_id="hexgrad/Kokoro-82M",
    config=str(BASE / "config.json"),
    model=str(BASE / "kokoro-v1_0.pth"),
).eval()

_voices = {}

def get_voice(name):
    if name not in _voices:
        path = BASE / "voices" / f"{name}.pt"
        if not path.exists():
            raise FileNotFoundError(f"No voice named '{name}'")
        _voices[name] = torch.load(path, weights_only=True)
    return _voices[name]

def synth_stream(text, voice_name, speed):
    """Yields one NumPy audio array per sentence, as each is ready."""
    voice = get_voice(voice_name)
    for sentence in re.split(r"(?<=[.!?])\s+", text.strip()):
        sentence = sentence.strip()
        if not sentence:
            continue
        ph, _ = g2p(sentence)
        if "❓" in ph:
            print("  (some words weren't in the dictionary and will be skipped)")
        if len(ph) > MAX_PH:
            print("  (sentence too long, truncated)")
            ph = ph[:MAX_PH]
        if not ph.strip():
            continue
        with torch.no_grad():
            audio = model(ph, voice[len(ph) - 1], speed=speed)
        yield audio.numpy()

def play(path):
    try:
        import winsound
        winsound.PlaySound(str(path), winsound.SND_FILENAME)
    except ImportError:
        import sounddevice as snd        # pip install sounddevice (non-Windows)
        data, sr = sf.read(str(path))
        snd.play(data, sr); snd.wait()

def speak_streaming(text, voice_name, speed):
    """Synthesizes sentences in a background thread while playing
    each finished one, so generation overlaps with playback."""
    q: "queue.Queue" = queue.Queue()

    def produce():
        try:
            for chunk in synth_stream(text, voice_name, speed):
                q.put(chunk)
        finally:
            q.put(None)  # sentinel: no more chunks

    threading.Thread(target=produce, daemon=True).start()

    i = 0
    played_any = False
    while True:
        chunk = q.get()
        if chunk is None:
            break
        played_any = True
        path = HERE / f"_chunk_{i % 2}.wav"   # alternate files, avoids write/play clash
        sf.write(path, chunk, SR)
        play(path)
        i += 1
    if not played_any:
        print("Nothing to say.")

def list_voices():
    return sorted(p.stem for p in (BASE / "voices").glob("*.pt") if p.stem[0] == "a")

def main():
    voice_name, speed = "af_heart", 1.0
    print("Type text and press Enter. Commands: /voice NAME, /voices, /speed N, /quit")
    while True:
        try:
            line = input(f"[{voice_name} x{speed}] > ").strip()
        except (EOFError, KeyboardInterrupt):
            break
        if not line:
            continue
        if line in ("/quit", "/exit"):
            break
        if line == "/voices":
            print(", ".join(list_voices())); continue
        if line.startswith("/voice "):
            name = line.split(maxsplit=1)[1]
            try:
                get_voice(name); voice_name = name
            except FileNotFoundError as e:
                print(e)
            continue
        if line.startswith("/speed "):
            try:
                speed = float(line.split()[1])
            except ValueError:
                print("Usage: /speed 1.2")
            continue
        speak_streaming(line, voice_name, speed)

if __name__ == "__main__":
    main()