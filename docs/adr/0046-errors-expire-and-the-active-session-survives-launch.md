# 0046: Errors are short-lived notices and the active session is restored on launch

- Status: accepted
- Date: 2026-12-19

## Context

The palette kept the last error string in renderer state (`ui.notice`) and
re-applied it on every render. A successful action called `setNotice("")`, but
any other render after an error brought the message back, so a fixed error
stayed on screen until the palette was relaunched. The message also occupied
space in the composer footer instead of behaving like a transient alert.

The sessions store was restored after `ready`, and the `ready` reducer rebuilt
the whole model from `initialModel()`. That made the startup path depend on the
order of two asynchronous steps and could leave the palette on a fresh empty
chat instead of the chat that was active before the app restarted.

## Decision

- Errors are rendered as a floating notice above the bottom composer, not as
  persistent renderer state. `setNotice` writes the text, shows the notice,
  restarts a 500 ms timer, and hides and clears the element when the timer
  fires. A new notice replaces the old one and restarts the timer; an empty
  message clears it immediately. The CSS `notice-pop` animation fades and
  lifts the notice over the same 500 ms, and the reduced-motion variant keeps
  it visible without motion for that window.
- The `ready` reducer preserves `sessions`, `activeSessionId`, `history`,
  `nextEntry`, and `nextSession` while it refreshes the daemon status, consent
  cards, and connection flags.
- Boot restores the stored sessions before invoking `ready`, then saves the
  restored (or initial) sessions after `ready`. The store is also saved on
  `pagehide`. A restart therefore opens the session that was active before the
  restart, and the palette does not add a second empty chat on launch.

## Alternatives considered

- **Keep the notice in renderer state and clear it on the next successful
  action only.** Rejected: the reported bug is exactly that a render re-shows
  an error the operator already fixed; the message must expire without waiting
  for a particular action.
- **Keep the notice permanently until dismissed.** Rejected: the operator asked
  for a short pop-up, and errors here are already duplicated in the activity
  rows and provider reply.
- **Create a new session on every launch.** Rejected: sessions are meant to
  survive restarts, and silently discarding the active conversation defeats the
  sessions feature.
- **Restore sessions only after `ready` and make `ready` preserve them.**
  Rejected as the sole fix: it still relies on the ordering of two asynchronous
  steps. Restoring first and preserving in `ready` makes both orders safe.

## Consequences

- An error disappears on its own after 0.5 s, and a re-render cannot revive it.
  A success can still clear it early.
- The notice overlays the conversation instead of shifting the composer, so
  showing it does not move the prompt under the pointer.
- The active session and its history survive a restart. The initial empty
  session is persisted on first launch, so the next launch restores it rather
  than creating another one.
- The renderer test count rises from 34 to 35; the new test asserts that
  `ready` keeps restored sessions and the active chat.
