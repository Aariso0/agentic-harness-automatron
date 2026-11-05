# Third-party notices

This file must be included with the published product. It lists every
dependency whose license requires attribution, a notice, or a disclosed
change, gathered from the license audits in `modules/*.md`.

Project model: **closed source, commercial** (see
`_shared/project-constraints.md` § Licensing). A gap in this file is a
shipping blocker, not paperwork.

## Dual-licensed dependencies — MIT elected

Six of the project's direct dependencies are published as `MIT OR Apache-2.0`:
`rullama-permission`, `serde`, `serde_json`, `chrono`, `thiserror`, `agnt`.

The project **elects the MIT option** for all of them. That election is what
keeps them out of this file. MIT's only obligation is preserving the copyright
notice, which already travels with the source. Electing Apache-2.0 instead
would pull every one of them in here, each with a NOTICE-carry-forward duty
and a modified-files statement.

This is a standing decision, not a formality. If any of these crates drops its
MIT option in a future release, that is a licensing change and must be
re-audited before the bump — not absorbed silently by a routine version
update. `rullama-permission` matters most here: it implements this project's
absolute security floor, and its permissiveness is a *choice* the project is
making, not a property of the code.

## Withdrawn: adabraka-gpui 0.5.1 (Apache-2.0)

**This dependency is no longer used.** The tray, status overlay, and global
hotkeys moved to the Qt UI (`ui/`), and `session-lifecycle` is now a headless
process supervisor. The entry is kept as an audit record, not a shipping
obligation. If a later change reintroduces a second GUI toolkit in the daemon,
the obligations below return with it.

Copyright 2022 - 2025 Zed Industries, Inc.
Licensed under the Apache License, Version 2.0. A copy of the license is
included in this distribution.

The copyright line above is reproduced from the header of the `LICENSE-APACHE`
file as published in the `adabraka-gpui` 0.5.1 crate. It names **Zed
Industries, Inc.**, not the fork's own `authors` field ("Adabraka Team"),
because `adabraka-gpui` is a fork of Zed's GPUI and the underlying code is
Zed's. The attribution has to name the actual copyright holder.

Obligations to discharge before shipping:

1. Include the full `LICENSE-APACHE` text in the distribution. The crate
   publishes no `LICENSE-MIT`, so Apache-2.0 is the only set of terms
   available — there is no MIT election available for this crate.
2. State any modifications made to `adabraka-gpui` files. The harness is
   expected to add daemon mode, system tray, global hotkeys, and a status UI
   on top of upstream GPUI, so this will likely apply.
3. Carry forward any upstream `NOTICE` contents. The published crate ships no
   `NOTICE` file, so there is nothing to carry forward from it today.
   Re-check if a later release adds one.

No trademark or brand-use restriction was found in the crate's license or
README. No Commons Clause, commercial-use rider, or added terms were found —
the `LICENSE-APACHE` is stock Apache-2.0 ending at "END OF TERMS AND
CONDITIONS". This is the canonical Semi-usable case, not a disguised
source-available license.

## Apache-2.0 items adopted for v2

| Item | Where | Obligation |
|---|---|---|
| `rmcp` 3.6.0 | `mcp-host`, `agent`, `mcp` | Apache-2.0 only; include the license text and carry forward any upstream NOTICE. |
| `Qwen2.5-0.5B` weights (only if Gate 2 selects the fallback) | `model-runtime` | Apache-2.0; include the model card's licence and NOTICE alongside the artefacts. |

`atspi` (`Apache-2.0 OR MIT`), `keyring`, `landlock`, `llama-cpp-2`, `evdev`,
and `serde` are dual-licensed; the project elects MIT, so they do not appear
here. `seccompiler` is `Apache-2.0 OR BSD-3-Clause`; elect BSD-3-Clause.
`whisper-rs` is `Unlicense`, which has no attribution duty.

## Coverage gap — transitive dependencies not fully audited

The original module cards were audited item by item. Their **transitive** trees
were not. This section records what was actually checked, so the gap is not
mistaken for a clean bill of health.

The `adabraka-gpui` tree below was spot-checked for the withdrawn dependency and
no longer ships. It is retained only to show the depth of the original check.

Spot-checked, not exhaustively audited: the 725 packages that
`adabraka-gpui` 0.5.1 resolves (94 direct dependencies), including the
Zed-lineage crates `blade-graphics`, `blade-macros`, `blade-util`,
`zed-font-kit`, `zed-scap`, `zed-xim`, `zed-reqwest`, and the graphics stack
`resvg`, `usvg`, `naga`, `metal`, `cosmic-text`, `lyon`, `taffy`, `x11rb`.

Every one of those checked is permissively licensed — MIT, Apache-2.0,
Unlicense, or `MIT OR Apache-2.0`. No GPL, AGPL, SSPL, BUSL, ELv2, or Commons
Clause was found anywhere in that tree. The remaining ~600 packages were not
examined individually.

Before ship, a full transitive scan (`cargo license` or equivalent) is needed.
A copyleft or source-available crate buried six levels down is exactly the
failure this file exists to prevent, and it is currently unchecked.
