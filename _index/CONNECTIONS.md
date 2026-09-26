# Connections Graph
- `session-lifecycle` $\rightarrow$ produces $\rightarrow$ `harness-runtime`
- `fs-permission-gate` $\rightarrow$ produces $\rightarrow$ `permission-decision`
- `file-command-exec` $\rightarrow$ consumes $\rightarrow$ `permission-decision`
- `file-command-exec` $\rightarrow$ produces $\rightarrow$ `execution-result`
- `ui-introspection` $\rightarrow$ produces $\rightarrow$ `ui-state-snapshot`
- `virtual-input` $\rightarrow$ produces $\rightarrow$ `input-action-result`
