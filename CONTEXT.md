# Project Context: Agentic Desktop Automation Harness

## Overview
The Harness is a capability layer that provides an AI agent (the "Controller") with a constrained set of OS-level primitives for filesystem access, UI introspection, and input control.

## Module Table
| Module | Purpose | Status |
|---|---|---|
| `session-manager` | Process lifecycle, status UI, and kill-switch | planned |
| `permission-gate` | Scoped-consent model and allow-list management | planned |
| `fs-shell-executor` | Filesystem and command execution primitives | planned |
| `ui-introspection` | Structured UI tree extraction and querying | planned |
| `input-controller` | Virtual mouse and keyboard interaction | planned |
| `api-gateway` | Stable function contract for the Controller | planned |

## Definition of "Done"
A module is "Done" when its card in `modules/` is fully researched, the tech stack is decided, the connections (consumes/produces) are explicitly defined, and the implementing agent has enough information to build it without guessing.
