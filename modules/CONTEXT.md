# `modules/` — Module cards

Each file is a blueprint card describing a module: purpose, stack, layout,
connections, and verification. Cards are the spec; implementations live under
`crates/`, `src/`, `packaging/`, or the filesystem as specified.

Cards at this level form the product pipeline:

| Group | Cards |
|---|---|
| Host and reasoning | `mcp-host`, `agent`, `model-runtime` |
| Perception and action | `ui-introspection/`, `ui-action`, `virtual-input`, `desktop-session` |
| Safety and execution | `fs-permission-gate`, `sandbox`, `session-lifecycle`, `file-command-exec` |
| Product surface | `voice`, `packaging`, `long-term-memory` |

The UI perception pipeline, its stages, and the stdio MCP adapter are grouped in
[`ui-introspection/`](ui-introspection/). Every other module is at the root of
this folder.
