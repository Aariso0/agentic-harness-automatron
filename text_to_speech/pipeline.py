import re
from ollama_chat import ask, MODEL
from tts import speak_streaming

def llm_to_speech(prompt, voice_name="af_heart", speed=1.0, model=MODEL):
    """Streams text from Ollama, buffers into sentences, and speaks each
    one as soon as it's complete."""
    buffer = ""
    for piece in ask(prompt, model=model):
        buffer += piece
        while True:
            match = re.search(r"[.!?]\s", buffer)
            if not match:
                break
            sentence, buffer = buffer[:match.end()], buffer[match.end():]
            print(sentence, end="", flush=True)
            speak_streaming(sentence, voice_name, speed)
    if buffer.strip():
        print(buffer)
        speak_streaming(buffer, voice_name, speed)
    print()

def main():
    voice_name, speed = "af_heart", 1.0
    print(f"Talking to {MODEL} with voice. Commands: /voice NAME, /speed N, /quit")
    while True:
        try:
            line = input(f"[{voice_name} x{speed}] ask> ").strip()
        except (EOFError, KeyboardInterrupt):
            break
        if not line:
            continue
        if line in ("/quit", "/exit"):
            break
        if line.startswith("/voice "):
            voice_name = line.split(maxsplit=1)[1]
            continue
        if line.startswith("/speed "):
            try:
                speed = float(line.split()[1])
            except ValueError:
                print("Usage: /speed 1.2")
            continue
        llm_to_speech(line, voice_name, speed)

if __name__ == "__main__":
    main()