# `modules/ui-introspection/` — UI perception and delivery

Group of module cards for the read-only UI introspection pipeline and its model-facing transport:

- `ui-introspection.md` — facade, contract, and integration
- `mcp.md` — stateless MCP client of the daemon's UI tools
- `tree-walker.md`, `node-arena.md`, `normalizer.md`, `pruner.md`, `query-engine.md`, `cache-manager.md`, `encoder.md`, `addresser.md`, `error-system.md` — pipeline stages
- `backend-trait.md`, `backend-fixture.md`, `backend-linux.md`, `backend-macos.md`, `backend-win.md` — OS/backends
- `finalizer.md` — executed merge plan

Blueprints are authoritative; implementations are in `crates/`. The wire shape is `docs/schema.md`; the daemon protocol is `docs/protocol.md`.
