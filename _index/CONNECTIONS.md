# Connections Graph
# Generated from the `consumes` / `produces` frontmatter of every card in `modules/`. Do not hand-edit; edit a card and regenerate.
- `file-command-exec` $\rightarrow$ consumes $\rightarrow$ `permission-decision`
- `file-command-exec` $\rightarrow$ produces $\rightarrow$ `execution-result`
- `fs-permission-gate` $\rightarrow$ produces $\rightarrow$ `permission-decision`
- `long-term-memory` $\rightarrow$ consumes $\rightarrow$ `permission-decision`
- `long-term-memory` $\rightarrow$ produces $\rightarrow$ `memory-fragment`
- `long-term-memory` $\rightarrow$ produces $\rightarrow$ `memory-briefing`
- `session-lifecycle` $\rightarrow$ produces $\rightarrow$ `harness-runtime`
- `ui-introspection` $\rightarrow$ produces $\rightarrow$ `ui-state-snapshot`
- `virtual-input` $\rightarrow$ produces $\rightarrow$ `input-action-result`
