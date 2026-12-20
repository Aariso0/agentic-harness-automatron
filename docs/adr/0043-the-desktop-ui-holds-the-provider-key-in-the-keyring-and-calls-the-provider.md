# 0043: The desktop UI holds the provider key in the keyring and calls the provider

- Status: accepted
- Date: 2026-12-14

## Context

The palette needs a settings surface where the operator pastes an OpenAI,
Anthropic, or OpenRouter key, and a prompt that reaches that provider. The
planner card (`modules/agent.md`) puts the key in the Secret Service under
`automatron` / `planner`, and keeps it out of the harness. The agent crate that
would own the planner call does not exist yet; the daemon's prompt handler
returns a fixed demo response, so nothing in the harness can use a key today.

The first prototype read and wrote the key by shelling out to `secret-tool`.
That works on a GNOME session, but it depends on a binary being on `PATH`, and
it parses stdout to decide whether an entry exists, so "no entry" and "keyring
unavailable" look the same and every call can fail silently.

Requirement R25.4 said the key is never written to disk. That wording predates a
keyring: a Secret Service entry is persisted by the platform, encrypted, and
owned by the operator's session. Keeping the old wording would rule out the
storage the planner card specifies.

## Decision

- The desktop UI stores the key in the OS keyring through the `keyring` crate
  (`Entry::new("automatron", "planner")`), the coordinates `modules/agent.md`
  already names. On Linux its default backend is the Secret Service over D-Bus.
- The entry value is one JSON object with the provider, the model, and the key,
  so all three survive a restart without a second plaintext settings file.
- `LlmSettingsView`, the only shape that crosses into the webview, carries
  `has_key` and `persisted` booleans and never the key. `Debug` on the key type
  prints `ApiKey(***)`, and provider error text is redacted against the key
  before it is shown.
- If the keyring is unavailable, the key stays in memory for the session, save
  reports `persisted: false`, and the pane says "held for this session only".
  Clear is idempotent: a missing entry is success.
- With a key saved, the UI process calls the provider directly with `reqwest`
  (`/v1/chat/completions` for OpenAI and OpenRouter, `/v1/messages` for
  Anthropic). The palette turns blue while the call is in flight, shows the
  reply, and restores the previous status; a failure is a typed message and
  restores the same way.
- R25.4 is rewritten to require the keyring and forbid every other sink: no
  file, log, event payload, or harness process.

## Alternatives considered

- **Keep the `secret-tool` subprocess.** Rejected: it adds a runtime `PATH`
  dependency, conflates a missing entry with a broken keyring, and cannot tell
  the UI whether a save persisted.
- **A settings file next to the app, mode 0600.** Rejected: plaintext on disk is
  exactly what R25.4 forbids, and it would be copied by backups.
- **An environment variable.** Rejected: it leaks into child processes and into
  `/proc/<pid>/environ`, and the operator cannot change it from the UI.
- **Wait for the agent crate and put the key and the call there.** Rejected for
  now: it leaves the requested settings surface with nothing to talk to. The
  keyring entry is shared, so the move into the agent process later does not
  change storage.
- **Proxy the provider call through the daemon.** Rejected: R25.4 and D18 keep
  the key out of the harness; a daemon proxy would put the key on the other side
  of the MCP trust boundary.

## Consequences

- The UI process must stay alive for a provider call. Daemon prompts still work
  when the key is absent, so the palette is useful without one.
- The keyring is now a runtime dependency of a saved key. A session without a
  Secret Service collection degrades to session-only instead of failing.
- The provider is called from the operator's desktop, so the provider sees the
  desktop's address and the operator pays for the tokens. The request carries no
  harness state, transcript, or memory.
- `reqwest` and `keyring` are new dependencies of the desktop UI workspace. They
  are not yet in `THIRD_PARTY_LICENSES/`, which only covers the root lock; that
  gap predates this change and is recorded in `status.md`.
- When the agent crate lands, the planner call moves there and the palette keeps
  the settings pane over the same keyring entry.
