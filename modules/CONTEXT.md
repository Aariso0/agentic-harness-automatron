# `modules/` — Module cards

Each file is a blueprint card describing a module: purpose, stack, layout, connections, and verification. Cards are the spec; implementations live under `crates/`, `src/`, or the filesystem as specified.

The UI perception pipeline, its stages, and the MCP transport are grouped in [`ui-introspection/`](ui-introspection/). Other modules remain at the root of this folder.
