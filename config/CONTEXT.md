# config — Factory Permission Profiles and Baseline Scopes

One job: Store factory reference configurations, default allowlists, denied overrides, and high-risk policies that govern agent access boundaries across sessions.

## Role
- **Factory** (stable baseline configurations; read on boot, updated only when human operator permanently expands scope or reconfigures policies).

## Inputs
- Baseline policy settings defined by developer/operator.
- Schema definitions from `modules/permission-gate.md`.

Do NOT load: Runtime audit logs or ephemeral session consent tokens.

## Files
- `permissions.json` — Persisted baseline scope containing `read_paths`, `write_paths`, `denied_paths`, and `high_risk_paths`.

## Process
1. On harness startup, `PermissionGate` reads `config/permissions.json`.
2. Validates JSON structure against `AllowListConfig`.
3. Compiles glob patterns via `rullama_permission::PathPattern`.
4. Enforces strict precedence: `denied_paths` override all `read_paths` / `write_paths`.

## Outputs
- In-memory `AllowList` compiled structures passed into `PermissionGate`.

## Human Check
- Verify that critical system directories (`/etc/**`, `/root/**`, `**/.git/**`, secrets/keys) remain in `denied_paths`.
- Ensure changes here are intentional and audited before deployment.
