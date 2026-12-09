# Automatron Desktop Voice Assistant (UI)

C++20 / Qt6 desktop AI assistant that connects to the Rust Agentic Harness via IPC (Windows Named Pipe on Windows, Unix domain socket / TCP on Linux).

## Prerequisites

### Windows
- **OS**: Windows 10/11 (x64)
- **Compiler**: MSVC (Visual Studio 2019/2022) with C++20 support
- **Build System**: CMake 3.21+
- **Qt Version**: Qt 6.4+ (Components: Core, Gui, Widgets, Network, Multimedia)

### Linux (Ubuntu / Debian / RHEL / Rocky Linux)
- **OS**: Ubuntu 22.04+, Debian, Fedora, RHEL, or Rocky Linux
- **Compiler**: GCC 11+ or Clang 13+ (supporting C++20)
- **Build System**: CMake 3.21+
- **Qt Version**: Qt 6.4+ development packages

Install the required Qt packages on Linux:

```bash
# Ubuntu / Debian
sudo apt update
sudo apt install -y build-essential cmake qt6-base-dev qt6-multimedia-dev libx11-dev

# Fedora / RHEL / Rocky Linux
sudo dnf install -y gcc-c++ cmake qt6-qtbase-devel qt6-qtmultimedia-devel libX11-devel
```

## Quick Build

### Windows
```cmd
# Configure with CMake (adjust Qt path if needed)
mkdir build && cd build
cmake -G "Visual Studio 17 2022" -A x64 -DCMAKE_PREFIX_PATH="C:/Qt/6.4.0/msvc2019_64" ..

# Build Release binary
cmake --build . --config Release

# Run the Assistant
.\bin\Voice-AI.exe
```

### Linux
```bash
# Configure and build
mkdir build && cd build
cmake -DCMAKE_BUILD_TYPE=Release ..
cmake --build . -j$(nproc)

# Run the Assistant
./bin/Voice-AI
```

## Using the Global CMake File

The repository ships a **root-level `CMakeLists.txt`** that wraps the UI package (and any other CMake packages in the future). Use it to build everything from the project root in one step:

```bash
# From the project root
mkdir build && cd build
cmake -DCMAKE_BUILD_TYPE=Release ..
cmake --build . -j$(nproc)
```

On Windows, pass the Qt prefix (and optionally a generator) the same way you would for the UI package directly:

```cmd
REM From the project root
mkdir build && cd build
cmake -G "Visual Studio 17 2022" -A x64 -DCMAKE_PREFIX_PATH="C:/Qt/6.4.0/msvc2019_64" ..
cmake --build . --config Release
```

The global CMake file adds the `ui/` subdirectory, so the `Voice-AI` binary is produced at `build/ui/bin/Voice-AI` (or `build/ui/bin/Voice-AI.exe` on Windows).

> **Note:** The per-package `ui/CMakeLists.txt` remains the authoritative build configuration for the UI. The root `CMakeLists.txt` is a convenience wrapper that simply `add_subdirectory(ui)`.

## Architecture
- **FloatingOrb**: 7-layer glassmorphic glow orb (80×80 px, frameless, always on top).
- **AssistantPopup**: Expandable chat window with streaming responses and inline consent cards.
- **HarnessIPCClient**: Manages the IPC connection to the harness (Windows Named Pipe `\.\pipe\automatron-harness` on Windows; Unix domain socket on Linux).
- **AgentWorker**: Background state machine (`Idle → Listening → Thinking → Executing → Terminated`) with cooperative cancellation tokens.

## How It Integrates with the Harness
1. `Voice-AI.exe` launches `automatron-harness` (from its `bin/` folder) as a child process.
2. The UI connects via IPC to send/receive NDJSON messages.
3. Harness sends **Consent Requests** (Tier 1/2) which appear as inline glassmorphic cards in the chat transcript.
4. User approvals are forwarded to the harness, which logs the decision and proceeds with filesystem operations.
5. Emergency Kill Switch (red ■) sends a `kill` message over the pipe and terminates the harness child process.

## Repository Structure
- `src/`: C++ source and header files
- `build/`: CMake build directory (excluded from git)
- `bin/`: Compiled executable output (excluded from git)
- `.gitignore`: Build artifacts and system files

## Hyprland / Wayland Usage Notes (Linux Only)

⚠️ **Important**: When running under a Wayland compositor (especially Hyprland), the floating orb and popup windows may exhibit visual glitches, fail to update position correctly, or not render as proper floating overlays. To ensure correct behavior as a desktop assistant overlay, add the following rules to your `hyprland.conf`:

```conf
# Force floating state for Automatron windows
windowrulev2 = floating, title:^Voice-AI$
windowrulev2 = noborder, title:^Voice-AI$
windowrulev2 = noblur, title:^Voice-AI$
windowrulev2 = focusfollowsmouse, title:^Voice-AI$

# Alternative class-based rules (if title doesn't match)
windowrulev2 = floating, class:^Voice-AI$
windowrulev2 = noborder, class:^Voice-AI$
windowrulev2 = noblur, class:^Voice-AI$
windowrulev2 = focusfollowsmouse, class:^Voice-AI$
```

These rules ensure:
- Windows stay floating (not tiled)
- No window borders or shadows that break the glassmorphic effect
- Background blur is disabled for proper transparency
- Mouse focus follows the window for intuitive interaction

Without these rules, you may experience:
- Visible bounding box artifacts around UI elements
- Incorrect window positioning on multi-monitor setups
- Visual glitches during state animations
- Poor integration with the desktop environment


## License
Source-available under the Automatron Source-Available Commercial License
(SACL) 1.0. See [`../LICENSE`](../LICENSE) and
[`../THIRD_PARTY_LICENSES/`](../THIRD_PARTY_LICENSES/README.md).