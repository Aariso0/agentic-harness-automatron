---
name: backend-linux
description: Linux AT-SPI2 implementation of both backend traits — read tree and native actions.
status: drafted
consumes: [ui-backend]
produces: [ui-state-snapshot, input-action-result]
last-updated: 2026-11-03
---

# Module: backend-linux

## Responsibility
Implements `UiBackend` on Linux and, uniquely in v1, `UiActionBackend`. Reads
the accessibility tree over the AT-SPI2 D-Bus and performs native actions
(`Action`, `EditableText`, `Component`) before any pointer fallback is
considered.

## Code reality

| | |
|---|---|
| Code | [`crates/backend-linux/`](../../crates/backend-linux/) |
| Contract | [`CONTEXT.md`](../../crates/backend-linux/CONTEXT.md) |
| Current shape | Binary `atspi-tree`, not a library |
| Builds | ✅ verified 2026-10-02 (`cargo check -p backend-linux`) |
| Automated tests | ❌ none — verification is a manual walk on a live session |

The crate is a **prototype**: bus connection, application enumeration, recursive
walk, JSON dump. It does not implement either trait, does not normalize roles,
does not map errors, and does not act. Gate 1 is the measurement that decides
how much of the plan survives contact with real applications.

## Exact Stack
- `atspi = "=0.30.0"` — pure-Rust AT-SPI2 over `zbus`. Apache-2.0 OR MIT (elect
  MIT). Pin exactly: 0.x breaks between minors.
- `zbus = "6.2.1"` — transitive through `atspi`; do not add it directly.
- `tokio = "1.54.1"` — runtime; D-Bus calls stay off the reactor.
- `serde` / `serde_json` — dump and test fixtures.
- `thiserror = "1.0"` — typed errors, workspace baseline.

## Why this shape
- **One backend, two traits.** Reading and acting hit the same accessible
  objects; splitting the crates would duplicate the connection and the path
  cache for no isolation gain. The traits stay separate, so the read path still
  cannot act.
- **AT-SPI before pointer.** `DoAction` is scoped to the widget, survives
  occlusion, and does not need `/dev/uinput`. It is also the only path that
  works when the target is in the user's seat and the session is Wayland.
- **Stable ids from the access path.** A bus address changes on restart; a
  structural path plus application id does not. Ids must survive a re-walk of an
  unchanged tree (R6.2).
- **Cache-first reads.** `org.a11y.atspi.Cache.GetItems` returns a subtree in one
  round trip; the current serial walk is the main reason the 500 ms target is
  missed. This is the work, not the design.

## Action surface

| Native interface | Used for | Fallback if absent |
|---|---|---|
| `org.a11y.atspi.Action.DoAction` | click, press, toggle, activate | pointer at node centre |
| `org.a11y.atspi.EditableText.SetTextContents` | set text, clear | key events |
| `org.a11y.atspi.Component.GrabFocus` | focus before typing | pointer click |
| `org.a11y.atspi.Value.SetCurrentValue` | sliders, spin boxes | key events |

The backend reports what a node offers (`actions(node)`); it never invents an
action. A missing action is `ActionNotOffered`, and `ui-action` decides whether
the pointer path is acceptable.

## File & Folder Layout
```
crates/backend-linux/
  Cargo.toml
  src/lib.rs          ← LinuxBackend; implements both traits
  src/bus.rs          ← a11y bus resolution, connection, reconnect
  src/walk.rs         ← budgeted walk, cycle guard, source-order children
  src/roles.rs        ← AT-SPI role → unified Role; unknown → generic + warning
  src/props.rs        ← names, bounds, states (Option-typed, never defaulted)
  src/actions.rs      ← Action / EditableText / Component / Value
  src/doctor.rs       ← a11y bus, toolkit flags, compositor, uinput
  src/bin/atspi-tree.rs ← the existing dump tool, kept for diagnosis
  tests/              ← dbus-run-session + Xvfb/headless sway against real apps
```

## Setup Sequence
1. Convert the crate to a library (`src/lib.rs`) and keep the dump binary as a
   diagnostic feature; do not delete it, it is how Gate 1 is run.
2. Resolve `$AT_SPI_BUS_ADDRESS` and connect. A missing bus is
   `BackendUnavailable` with the exact env var and the toolkit flag to enable.
3. Implement `UiBackend`: source-order children, `Option`-typed properties, role
   normalization, typed errors. **Remove every `.ok()`/`unwrap_or_default()`** —
   the prototype's error swallowing is incompatible with R5.1.
4. Implement `UiActionBackend` with the four interfaces above. `invoke` maps a
   D-Bus `UnknownObject`/`ServiceUnknown` to `ElementStale`.
5. Implement `doctor`: a11y bus reachable, `toolkit-accessibility` for GTK,
   `ACCESSIBILITY_ENABLED` for common toolkits, compositor type, `/dev/uinput` present and the
   user in the `automatron` group.
6. Wire `--ui-backend linux` in `src/main.rs`; keep `fixture` as the default for
   tests and `none` for a read-disabled daemon.

## Connections
- Consumes: `backend-trait` (implements both traits), `error-system` (maps D-Bus
  errors to `IntrospectionError` / `NodeError`).
- Produces: `NodeRef` (AT-SPI path), `ui-state-snapshot` (through the pipeline),
  and `input-action-result` (native action outcome, method `atspi`).

## Excluded
- Does not inject pointer or keyboard events. That is `virtual-input`; this
  backend only reports that it cannot act natively.
- Does not decide consent. `ui-action` asks the gate; the backend only invokes
  after a granted decision.
- Does not read text values from password fields. Credential-material fields are
  redacted before they enter a snapshot.
- Does not handle macOS or Windows. Those backends are separate cards.
- Does not support X11-only accessibility paths that bypass AT-SPI. One protocol
  on Linux, not two.

## Open Questions
None. Coverage (7/10 apps, no crash on the rest) is Gate 1's measurement; if it
fails, the fallback is documented on `ui-action` and `desktop-session`, not
improvised here.

## Implementation Notes
- **Cycle guard is mandatory.** Some apps expose one accessible object through
  several child references; an unguarded walk does not terminate.
- **Source order, not reverse.** The prototype pops children in reverse; that is
  wrong for structural ids, which must be reproducible.
- **Errors are typed at the boundary.** A property read that fails is `None`
  only when the OS genuinely did not report it; a transport failure is an error.
- **D-Bus calls on `spawn_blocking`.** The daemon already does this; keep it.
- **Test fixture is real.** `dbus-run-session` plus Xvfb or headless sway against
  Firefox, a desktop app, and a terminal. Mocking AT-SPI would test the mock.
