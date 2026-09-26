# Project Context: Agentic Desktop Automation Harness

## Overview
The Harness is a capability layer that sits between an autonomous AI agent (the Controller) and the host operating system. It provides the agent with the ability to see the UI, interact with it via virtual input, and perform filesystem/shell operations under a strict, semi-automatic permission model.

## Module Table
| Module | Purpose |
|---|---|
| `session-lifecycle` | Background process management, status UI, and kill-switch. |
| `fs-permission-gate` | Two-tier scoped-consent: General Consent Gate for out-of-scope paths, Credential Gate for high-risk and denied paths. |
| `file-command-exec` | Filesystem and shell primitives. |
| `ui-introspection` | Structured UI spanning-tree extraction interface. |
| `virtual-input` | Virtual mouse and keyboard control interface. |
| `long-term-memory` | Durable, token-bounded knowledge store that outlives a session. The harness stores and serves; the controller decides what is worth remembering. |

## Definition of "Done"
A module is considered **done** (`drafted`) when its module card provides:
1. An exact, named tech stack (libraries and versions).
2. A complete file and folder layout.
3. A concrete setup sequence for the implementing agent.
4. A verified connection map (consumes/produces) that allows another agent to build it in isolation.
