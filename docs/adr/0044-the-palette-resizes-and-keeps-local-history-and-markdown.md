# 0044: The palette resizes, keeps local conversation history, and renders Markdown

- Status: accepted
- Date: 2026-12-18

## Context

The palette window was fixed at 680×520 px with `resizable: false`, and the
panel was sized to a fixed 656 px width with a 496 px max height. An operator
who wanted a larger view or a smaller corner panel could not resize it. Because
the window is frameless (`decorations: false`), enabling resizing in
`tauri.conf.json` alone still leaves no visible or draggable resize edge.

The webview kept only the current answer in memory and replaced it on the next
prompt. Hiding or relaunching the palette lost the previous prompt and reply,
and there was no scrollable conversation history to look back at. Agent replies
were inserted as plain text into a single `<p>`, so Markdown formatting arrived
as literal punctuation.

## Decision

- The `palette` window is `resizable: true` with `minWidth: 420` and
  `minHeight: 320`. The panel fills the window, and the workspace is the
  vertical scroll container with `overscroll-behavior: contain`.
- Eight transparent edge and corner handles in `web/index.html` call Tauri's
  `getCurrentWindow().startResizeDragging(direction)` on primary `pointerdown`
  so the frameless window can be resized from any side. The capability
  `core:window:allow-start-resize-dragging` is added to
  `capabilities/default.json` because `core:default` does not include it. The
  renderer guards on the presence of `window.__TAURI__.window` so the headless
  state checks that mock only `core` and `event` still load.
- The reducer keeps a `history` of `user` and `assistant` entries. Daemon
  prompts and replies are recorded once (on prompt submission and
  `response_complete`), provider prompts and replies are recorded on
  `chat-start` and `chat-complete`, and a failed daemon submission removes the
  optimistic user entry. History is capped at the newest 200 entries.
- History is persisted client-side in the webview's `localStorage` under
  `automatron.chat-history.v1`, restored and sanitized on boot, and saved when
  the reducer replaces the history array. It is never sent to the daemon or
  model context.
- Assistant content renders a Markdown subset: headings, paragraphs, fenced
  code blocks, inline code, bold, italics, bullet and ordered lists,
  blockquotes, horizontal rules, and `http(s)` links. The parser is a
  dependency-free pure function in `web/render.js`; the DOM builder in
  `web/app.js` uses `createElement`, `textContent`, and `createTextNode`, never
  `innerHTML`. Raw HTML stays as text and non-`http(s)` links stay as text.
- Clicking a rendered link does not navigate the webview. It invokes the
  `open_external_url` Tauri command, which accepts only `http`/`https` URLs with
  a host and launches `xdg-open` with stdio detached. Link validation lives in
  `src/app_state.rs` and has unit tests.

## Alternatives considered

- **Rely on window decorations or a compositor-provided resize border.**
  Rejected: the palette is deliberately frameless with no title bar, and
  relying on the compositor would leave the window unresizable under some
  window managers.
- **Render Markdown with a bundled library or allow raw HTML.** Rejected: the
  webview has no Node build step or bundler and the crate is dependency-free on
  the JavaScript side; a small DOM-only subset avoids adding a build pipeline
  and avoids `innerHTML` injection risk from untrusted model output.
- **Keep conversation history in the daemon or a file next to the app.**
  Rejected for this change: the daemon owns agent state, while the recalled
  palette content is operator convenience that must not widen agent context or
  permissions. `localStorage` survives hide/relaunch without a new on-disk
  store or new IPC surface.
- **Open links with the webview's default navigation or a new window.**
  Rejected: default navigation would replace the palette itself, and a new
  webview window would leave the palette stack and require another window
  lifecycle. Delegating to `xdg-open` keeps the palette in place.

## Consequences

- Long conversations scroll inside the palette, and the prompt and previous
  reply are still available after hiding and relaunching the desktop UI.
- History is per-webview storage, not shared across machines or users and not
  fed back into the agent. Clearing the webview data clears it.
- Assistant replies are rendered into DOM nodes; the renderer cannot interpret
  stored or model-supplied Markdown as HTML.
- External link opening depends on `xdg-open` being available on `PATH`; a
  failure is shown as a palette notice.
- The resize handles overlap a thin strip along each window edge; the panel
  keeps an inset so the handles do not cover the prompt or footer controls.
