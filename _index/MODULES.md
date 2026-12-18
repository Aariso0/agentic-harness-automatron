# Module Status

- [ ] session-lifecycle: Daemon session state, read-only status, and stop/resume controls; completion is pending a real hotkey registration path.
- [x] fs-permission-gate: Two-tier scoped-consent (General Consent + Credential Gate) and path allow-listing, with a non-configurable credential-material floor [IMPLEMENTED & TESTED, 54 tests] (`src/fs_permissions/`)
- [x] file-command-exec: Filesystem and shell primitives.
- [x] ui-introspection: The read-only perception pipeline: `get_ui_tree` and `find_element` over a bounded, normalized, id-addressed tree. No action verbs. [IMPLEMENTED & TESTED] (`crates/ui-introspection/`)
- [x] mcp: Model-facing MCP server over stdio; a stateless client of the daemon's `get_ui_tree` / `find_element` / `invalidate` / `doctor` channel. [IMPLEMENTED & TESTED] (`crates/mcp/`)
- [x] virtual-input: Virtual mouse and keyboard control interface.
- [ ] long-term-memory: Persists agent knowledge across sessions as plain, operator-readable records and serves a token-bounded slice back. Filesystem-gated; stores and serves, never interprets, scores, or ranks.
