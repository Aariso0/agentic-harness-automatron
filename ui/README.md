# Automatron Desktop Voice Assistant (UI)

C++20 / Qt6 desktop AI assistant that connects to the Rust Agentic Harness via Windows Named Pipe.

## Prerequisites
- **OS**: Windows 10/11 (x64)
- **Compiler**: MSVC (Visual Studio 2019/2022) with C++20 support
- **Build System**: CMake 3.21+
- **Qt Version**: Qt 6.4+ (Components: Core, Gui, Widgets, Network, Multimedia)

## Quick Build
```cmd
# Configure with CMake (adjust Qt path if needed)
mkdir build && cd build
cmake -G "Visual Studio 16 2019" -DCMAKE_PREFIX_PATH="C:/Qt/6.4.0/msvc2019_64" ..

# Build Release binary
cmake --build . --config Release

# Run the Assistant
.\bin\Voice-AI.exe
```

## Architecture
- **FloatingOrb**: 7-layer glassmorphic glow orb (80×80 px, frameless, always on top).
- **AssistantPopup**: Expandable chat window with streaming responses and inline consent cards.
- **HarnessIPCClient**: Manages the Windows Named Pipe (`\.\pipe\automatron-harness`) to the Rust harness.
- **AgentWorker**: Background state machine (`Idle → Listening → Thinking → Executing → Terminated`) with cooperative cancellation tokens.

## How It Integrates with the Rust Harness
1. `Voice-AI.exe` launches `automatron-harness.exe` (from its `bin/` folder) as a child process.
2. The UI connects via a Windows Named Pipe to send/receive NDJSON messages.
3. Harness sends **Consent Requests** (Tier 1/2) which appear as inline glassmorphic cards in the chat transcript.
4. User approvals are forwarded to the harness, which logs the decision and proceeds with filesystem operations.
5. Emergency Kill Switch (red ■) sends a `kill` message over the pipe and terminates the harness child process.

## Repository Structure
- `src/`: C++ source and header files
- `build/`: CMake build directory (excluded from git)
- `bin/`: Compiled executable output (excluded from git)
- `.gitignore`: Build artifacts and system files

## License
Proprietary.
