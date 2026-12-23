# 0045: The palette adds a sessions sidebar and a Claude-style conversation layout

- Status: accepted
- Date: 2026-12-18

## Context

The palette kept one linear conversation history (`automatron.chat-history.v1`)
and showed it as a single scroll of cards above a header-mounted answer and the
prompt composer. An operator could not start a second conversation, return to an
earlier one, or remove one without clearing the whole history. The single-pane
layout also left the prompt above the activity and consent cards rather than at
the bottom of the conversation, unlike modern agentic desktop apps.

The settings pane already persists provider, model, key, and base URL in the OS
keyring under `automatron` / `planner` ([D43](0043-the-desktop-ui-holds-the-provider-key-in-the-keyring-and-calls-the-provider.md)).
Sessions are operator convenience rather than provider secrets, so they belong in
local app storage, not the keyring or project files.

## Decision

- The header is replaced by a two-pane layout: a dark left sidebar (`Automatron`
  brand, `New chat` button, `Recents` session list, Stop/Resume and Settings at
  the bottom) and a main conversation pane with a top bar (active chat title and
  status pill), a centred scrollable conversation/empty state, and a rounded
  bottom composer with a send button. The sidebar collapses behind a top-bar
  toggle and remembers that preference under `automatron.sidebar-collapsed.v1`.
- Renderer state carries `sessions` and `activeSessionId`; each session is
  `{ id, title, history }` with the same capped/sanitized history entries as
  before. New sessions start empty, selection switches `history` to the chosen
  session, and deleting the active session selects a remaining one or starts a
  fresh empty session when none remain. New chat reuses an already empty active
  session instead of stacking blank sessions. At most 50 sessions are kept, and
  each session's history is capped at the newest 200 entries.
- Session titles derive from the first user prompt in the session, collapsed to
  one line and truncated to 48 characters; sessions with no user prompt read
  `New chat`.
- Sessions persist in the webview's `localStorage` under
  `automatron.sessions.v1` as `{ version, activeSessionId, sessions }`. On boot
  the store is validated and sanitized. If no sessions store exists but the
  legacy `automatron.chat-history.v1` history does, that history is migrated into
  one session so earlier conversations are not lost.
- Switching, creating, or deleting a session clears transient streamed answer,
  activity rows, and completion state. Consent cards stay global across
  sessions. Session controls are disabled while a provider request is in flight
  so a streaming reply cannot land in the wrong conversation.
- The prompt textarea auto-grows up to 140 px and sits in the bottom composer;
  Enter sends, Shift+Enter inserts a newline, and the existing status, consent,
  settings, tray, and resize-handle contracts are preserved.

## Alternatives considered

- **One session per browser-storage key.** Rejected: enumerating keys is fragile
  and loses the active-session id and ordering metadata in one validated record.
- **Persist sessions in the daemon or a file next to the app.** Rejected:
  sessions are client-side convenience and must not enter agent context or the
  daemon trust boundary, and no new on-disk store or IPC surface is needed.
- **Keep a single history and add a "clear chat" button.** Rejected: the goal is
  multiple sessions with independent histories, like the desktop chat apps the
  operator is used to.
- **Store provider settings alongside sessions in `localStorage`.** Rejected:
  [D43](0043-the-desktop-ui-holds-the-provider-key-in-the-keyring-and-calls-the-provider.md)
  and R25.4 require the key and provider settings to stay in the OS keyring.
- **Derive session titles from model-generated summaries.** Rejected: that would
  require an extra provider call or leak conversation content to a summarizer;
  the first prompt is deterministic, offline, and already available.

## Consequences

- Operators can keep several chats side by side, switch between them, and
  delete unwanted ones; each session persists across hiding and relaunching the
  app on the same machine and webview profile.
- Existing single-history installations migrate to a single saved session on
  first boot; the legacy key is left in place and no longer written.
- Local storage never leaves the operator's machine and never reaches the
  daemon, model context, logs, or audit log. Clearing webview data clears all
  sessions.
- The layout now matches the Claude Desktop sidebar/conversation/composer shape
  while remaining dependency-free, DOM-only, and inside the same frameless
  resizable window.
- `web/render.js`, `web/app.js`, `web/index.html`, `web/styles.css`, and
  `web/render.test.mjs` grow to cover sessions, migration, and the new layout;
  renderer tests increase from 27 to 34.
