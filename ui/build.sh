#!/bin/bash
# Linux build script for the Automatron Desktop Voice Assistant (UI).
# Mirrors the behavior of `build_msvc.bat` for Linux environments.

set -euo pipefail

echo "==========================================="
echo "Building Automatron Assistant (Linux / GCC)"
echo "==========================================="

echo
echo "Preparing build directory..."
mkdir -p build
cd build

echo
echo "Configuring CMake..."
cmake -DCMAKE_BUILD_TYPE=Release ..

echo
echo "Building with $(nproc) threads..."
cmake --build . -j$(nproc) --config Release

echo
echo "Done! Binary is at: build/bin/Voice-AI"
