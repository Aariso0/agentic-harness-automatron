# `modules/ui-introspection/` — UI perception and its transport

Group of module cards for the read-only UI introspection pipeline and the
pieces that sit immediately around it:

- `ui-introspection.md` — facade, contract, and integration
- `mcp.md` — stdio adapter over the MCP gateway (kept here for link stability;
  the module itself is no longer part of the perception pipeline)
- `tree-walker.md`, `node-arena.md`, `normalizer.md`, `pruner.md`, `query-engine.md`, `cache-manager.md`, `encoder.md`, `addresser.md`, `error-system.md` — pipeline stages
- `backend-trait.md`, `backend-fixture.md`, `backend-linux.md`, `backend-macos.md`, `backend-win.md` — OS/backends; `backend-trait` now defines both `UiBackend` and `UiActionBackend`
- `finalizer.md` — executed merge plan

The action layer (`ui-action`, `virtual-input`), the host (`mcp-host`), and the
agent (`agent`) are cards at the root of `modules/`. Blueprints are
authoritative; implementations are in `crates/`. The wire shape is
`docs/api/schema.md`; the daemon protocol is `docs/api/protocol.md`.
