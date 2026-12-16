import ollama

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

def main():
    print(f"Chatting with {MODEL}. Type /quit to exit.")
    while True:
        try:
            prompt = input("ask> ").strip()
        except (EOFError, KeyboardInterrupt):
            break
        if not prompt or prompt in ("/quit", "/exit"):
            break
        for piece in ask(prompt):
            print(piece, end="", flush=True)
        print()

if __name__ == "__main__":
    main()