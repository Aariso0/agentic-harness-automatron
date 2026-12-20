# Agent Documentation Index

This is the master index for `docs/agent-docs/`. Consult the relevant document
before investigating or changing a subsystem. Every maintained agent
documentation file must have an entry here.

## Architecture

| Document | Path | Description | Keywords | Consult when |
|---|---|---|---|---|
| System Internals | [`architecture/system-internals.md`](architecture/system-internals.md) | Repository internals: process boundaries, crate layout, data ownership, and the permission/IPC/MCP execution paths | architecture, crates, daemon, ipc, mcp, permission gate, memory, dependency map | You need the shape of the system or which component owns a behaviour |

## Reference

| Document | Path | Description | Keywords | Consult when |
|---|---|---|---|---|
| Code Map | [`reference/code-map.md`](reference/code-map.md) | Purpose of each source file and test, including the desktop UI and release tooling | code map, files, modules, tests, entry points | You need to find where a behaviour lives or what a file is responsible for |

## Investigations

| Document | Path | Description | Keywords | Consult when |
|---|---|---|---|---|
| Engine Gate | [`investigations/engine-gate.md`](investigations/engine-gate.md) | Blocking decision on the extraction engine, evidence required, and candidate evaluation | engine gate, atspi, uia, axuielement, backend, decision | You are touching the Linux backend or questioning the backend engine choice |
| Project History | [`investigations/history.md`](investigations/history.md) | Chronological record of durable project events, decisions, and verification baselines | history, chronology, baselines, incidents, decisions | You need historical rationale or a prior verification result |
