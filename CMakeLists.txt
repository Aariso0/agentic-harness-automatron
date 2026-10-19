cmake_minimum_required(VERSION 3.21)

# Global build wrapper for the Agentic Desktop Automation Harness.
# This file aggregates all CMake packages in the repository (currently the
# `ui/` Qt6 desktop assistant) so the whole project can be configured and
# built from the project root in a single step:
#
#   mkdir build && cd build
#   cmake -DCMAKE_BUILD_TYPE=Release ..
#   cmake --build . -j$(nproc)
#
# The per-package `ui/CMakeLists.txt` remains the authoritative build
# configuration for the UI. This file only wires the subdirectories together.

project(AutomatronHarness VERSION 1.0.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# Default to a Release build when the generator does not support multi-config
# generators (e.g. Unix Makefiles / Ninja on Linux).
if(NOT CMAKE_BUILD_TYPE AND NOT MSVC)
    set(CMAKE_BUILD_TYPE Release CACHE STRING
        "Build type (Debug, Release, RelWithDebInfo, MinSizeRel)" FORCE)
endif()

# Aggregate all packages. Add future CMake packages here as they land.
add_subdirectory(ui)