# 0042: The palette stays open on focus loss and is opaque without window blur

- Status: accepted
- Date: 2026-12-14

## Context

The palette followed the Raycast pattern: a floating panel that dismisses itself
when it loses focus. On the shipped Linux target that pattern is unusable. A
Wayland compositor decides which window gets focus and may deny it to a
newly shown window, and a tray menu takes focus while it is open. The palette
therefore hid itself before the operator could read it, and again whenever the
tray menu opened. The window event that implemented the dismissal is in
`crates/desktop-ui/src/main.rs`.

The panel was also a frosted surface: a 76% opaque background with a
`backdrop-filter` blur. A window cannot blur what is behind it; the blur only
sees the document. On macOS the compositor supplies the blur, and on Linux
nothing does, so every bright window behind the palette showed through the
panel and the text lost contrast. The 520 px window also sized itself from the
content, so the keycap footer sat directly under the prompt and the rest of the
window was transparent dead space.

## Decision

- Losing focus no longer hides the palette. Close and Escape hide it, and the
  tray is the way back.
- The panel background is 96% opaque and the `backdrop-filter` declarations are
  removed. The remaining 4% keeps the panel tied to the desktop without letting
  it wash out.
- The document and body fill the viewport and the workspace grows, so the
  keycap footer is pinned to the bottom of the window.

## Alternatives considered

- **Keep focus-loss dismissal and special-case the tray menu.** Rejected: the
  compositor can deny or move focus for reasons the application cannot observe,
  so the palette would still dismiss itself unpredictably.
- **A compositor blur or a layer-shell surface.** Rejected: it would tie the
  palette to one compositor and add a second windowing stack for a cosmetic
  effect.
- **A fully opaque window with no transparency.** Rejected: the rounded panel
  and its shadow need a transparent window; only the background needs to be
  opaque.
- **A window that resizes to its content.** Rejected: the palette is a fixed
  command surface; an activity list that grows and shrinks the window would move
  the prompt under the pointer.

## Consequences

- The palette stays on screen until Escape, Close, or the tray hides it, so it
  can overlap other windows like a normal always-on-top panel.
- The panel looks the same over a dark and a bright desktop.
- The activity area keeps the empty middle of the window when there is nothing
  to show, and the footer stays at the bottom.
