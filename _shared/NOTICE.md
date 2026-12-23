# Third-party notices

Automatron is released under the Automatron Source-Available Commercial
License (SACL) 1.0. The authoritative third-party attribution record is
[`THIRD_PARTY_LICENSES/`](../THIRD_PARTY_LICENSES/README.md): it holds the
per-crate Rust notices for the root workspace, the Python dependency notices,
and the full license texts. This file only records the policy and the exceptions.

A gap in the generated notice folder is a shipping blocker, not paperwork.

## License election

Most Rust dependencies are published as `MIT OR Apache-2.0` or
`Apache-2.0 OR MIT`. The project **elects the MIT option**. The notice folder
still preserves both texts for dual-licensed crates, so a change of election
does not require re-fetching them.

`rullama-permission` matters most here: it implements this project's absolute
security floor. Its permissiveness is a choice the project is making, not a
property of the code. If it drops its MIT option in a future release, that is a
licensing change to re-audit before the bump.

## Recorded exceptions

| Component | License | Position |
|---|---|---|
| `option-ext` 0.2.0 | MPL-2.0 | File-level copyleft. Accepted; the MPL-covered source remains available in the published crate and this repository. Not a precedent for GPL, AGPL, or LGPL. |
| `r-efi` 6.0.0 | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | Either/or. MIT elected; no LGPL obligation taken. |
| `unicode-ident` 1.0.26 | `(MIT OR Apache-2.0) AND Unicode-3.0` | Unicode-3.0 applies to the Unicode tables and is reproduced in the notice file. |

## Audit status

The full resolved tree was audited on 2026-12-09 from `cargo metadata` against
`Cargo.lock`: 182 third-party registry crates, every one with a declared
license. No GPL, AGPL, SSPL, BUSL, ELv2, or non-commercial crate is present.
Target-gated crates are included in the census.

## Historical record: adabraka-gpui 0.5.1

The dependency is no longer used. It was Apache-2.0, copyright 2022–2025 Zed
Industries, Inc., and the tray, status overlay, and global hotkeys moved to the
desktop UI. The record is kept so the attribution history is not lost. If a later
change reintroduces that toolkit, its Apache-2.0 obligations return with it.

## Desktop UI and Python

The desktop UI resolves its own dependencies in `crates/desktop-ui/Cargo.lock`,
separately from the root workspace. Its notice set is not yet generated, so the
Rust index under `THIRD_PARTY_LICENSES/rust-crates/` does not cover Tauri, wry,
or tray-icon. Generating that set before the next public release is a shipping
task.

The Python packages in `Virtual_Input/requirements.txt` are recorded in
[`THIRD_PARTY_LICENSES/python-dependencies.md`](../THIRD_PARTY_LICENSES/python-dependencies.md).

WebKitGTK 4.1, GTK 3, and libayatana-appindicator are distro-provided system
libraries. The deb, rpm, and AppImage declare them as runtime dependencies and
do not vendor their sources.
