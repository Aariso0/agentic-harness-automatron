cmake_minimum_required(VERSION 3.21)

if(EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/VERSION")
    file(STRINGS "${CMAKE_CURRENT_SOURCE_DIR}/VERSION" AUTOMATRON_VERSION LIMIT_COUNT 1)
elseif(EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/../VERSION")
    file(STRINGS "${CMAKE_CURRENT_SOURCE_DIR}/../VERSION" AUTOMATRON_VERSION LIMIT_COUNT 1)
else()
    message(FATAL_ERROR "VERSION file not found")
endif()
string(STRIP "${AUTOMATRON_VERSION}" AUTOMATRON_VERSION)
string(REGEX MATCH "^[0-9]+\\.[0-9]+\\.[0-9]+" AUTOMATRON_CMAKE_VERSION "${AUTOMATRON_VERSION}")
if(NOT AUTOMATRON_CMAKE_VERSION)
    message(FATAL_ERROR "VERSION must start with x.y.z, got '${AUTOMATRON_VERSION}'")
endif()

project(VoiceAI VERSION ${AUTOMATRON_CMAKE_VERSION} LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)
set(CMAKE_AUTOUIC ON)

# Find Qt6
find_package(Qt6 REQUIRED COMPONENTS
    Core
    Gui
    Widgets
    Network
)

# Multimedia is optional - only required for audio features
find_package(Qt6 COMPONENTS Multimedia)

# Source files
set(SOURCES
    src/main.cpp
    src/FloatingOrb.h
    src/FloatingOrb.cpp
    src/AssistantPopup.h
    src/AssistantPopup.cpp
    src/AgentWorker.h
    src/AgentWorker.cpp
    src/ISpeechToText.h
    src/MockSpeechToText.h
    src/MockSpeechToText.cpp
    src/AudioManager.h
    src/AudioManager.cpp
    src/ILLMClient.h
    src/HarnessIPCClient.h
    src/HarnessIPCClient.cpp
    src/MockLLMClient.h
    src/MockLLMClient.cpp
    src/ToolExecutor.h
    src/ToolExecutor.cpp
    src/WindowsIntegration.h
    src/WindowsIntegration.cpp
    src/HotkeyMonitor.h
    src/HotkeyMonitor.cpp
    src/NotificationManager.h
    src/NotificationManager.cpp
)

# Create executable
# WIN32 flag hides the console on Windows; on Linux it is ignored
if(WIN32)
    add_executable(${PROJECT_NAME} WIN32 ${SOURCES})
else()
    add_executable(${PROJECT_NAME} ${SOURCES})
endif()

# Link Qt libraries
target_link_libraries(${PROJECT_NAME} PRIVATE
    Qt6::Core
    Qt6::Gui
    Qt6::Widgets
    Qt6::Network
)

if(Qt6Multimedia_FOUND)
    target_link_libraries(${PROJECT_NAME} PRIVATE Qt6::Multimedia)
    target_compile_definitions(${PROJECT_NAME} PRIVATE HAVE_QT_MULTIMEDIA)
endif()

# Set output directory and binary name
set_target_properties(${PROJECT_NAME} PROPERTIES
    RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/bin"
    OUTPUT_NAME "Voice-AI"
)

target_compile_definitions(${PROJECT_NAME} PRIVATE
    AUTOMATRON_VERSION="${AUTOMATRON_VERSION}"
)

# Platform-specific settings
if(WIN32)
    target_compile_definitions(${PROJECT_NAME} PRIVATE
        UNICODE
        _UNICODE
    )
    # Link against required Windows libraries for hotkeys and power status
    target_link_libraries(${PROJECT_NAME} PRIVATE
        user32
        shell32
        powrprof
    )
elseif(UNIX AND NOT APPLE)
    # Linux specific settings
    find_package(X11)
    if(X11_FOUND)
        target_link_libraries(${PROJECT_NAME} PRIVATE X11)
    endif()
endif()