import re, asyncio
import ollama
from speak_client import SpeakSession

MODEL = "qwen3:4b"

def ask(prompt, model=MODEL):
    """Streams raw text chunks from Ollama."""
    stream = ollama.chat(
        model=model,
        messages=[{"role": "user", "content": prompt}],
        stream=True,
    )
    for chunk in stream:
        yield chunk["message"]["content"]

async def llm_to_speech(prompt, voice="af_heart", speed=1.0, model=MODEL):
    buffer = ""
    async with SpeakSession() as session:
        for piece in ask(prompt, model=model):
            buffer += piece
            while True:
                match = re.search(r"[.!?]\s", buffer)
                if not match:
                    break
                sentence, buffer = buffer[:match.end()], buffer[match.end():]
                print(sentence, end="", flush=True)
                await session.say(sentence, voice, speed)
        if buffer.strip():
            print(buffer)
            await session.say(buffer, voice, speed)
    print()

def main():
    voice, speed = "af_heart", 1.0
    print(f"Talking to {MODEL} over the TTS server. Commands: /voice NAME, /speed N, /quit")
    while True:
        try:
            line = input(f"[{voice} x{speed}] ask> ").strip()
        except (EOFError, KeyboardInterrupt):
            break
        if not line:
            continue
        if line in ("/quit", "/exit"):
            break
        if line.startswith("/voice "):
            voice = line.split(maxsplit=1)[1]
            continue
        if line.startswith("/speed "):
            try:
                speed = float(line.split()[1])
            except ValueError:
                print("Usage: /speed 1.2")
            continue
        asyncio.run(llm_to_speech(line, voice, speed))

if __name__ == "__main__":
    main()