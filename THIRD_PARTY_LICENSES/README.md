# Third-Party Licenses

Automatron is licensed under the Automatron Source-Available Commercial
License (SACL) 1.0; see [../LICENSE](../LICENSE). SACL 1.0 covers the
Licensor's original work only. Third-party components remain under their own
licenses, and this folder preserves every applicable notice and license text.

## Contents

| Path | What it covers |
|---|---|
| [`rust-crates/`](rust-crates/) | One notice file per Rust crate resolved by `Cargo.lock`, with the license files published in that crate. |
| [`python-dependencies.md`](python-dependencies.md) | Python packages listed in `Virtual_Input/requirements.txt`. |
| [`qt-dependencies.md`](qt-dependencies.md) | Qt 6 modules used by the UI in `ui/`. |

## How this folder was produced

The Rust index is generated from `cargo metadata` against the resolved
`Cargo.lock`; each crate's notice file reproduces the license, copying,
notice, and authors files actually published inside that crate tarball, at the
exact version resolved by the lockfile. Crates that publish no license file
have their declared manifest license reproduced instead, with that fact stated
in the file.

Dual-licensed crates are reproduced with all the license texts the crate
publishes. The project's standing election remains the MIT option for
`MIT OR Apache-2.0` crates; the extra Apache-2.0 text is preserved so the
notice is complete even if that election changes.

## License summary

- `MIT OR Apache-2.0`: 104
- `MIT`: 41
- `Apache-2.0 OR MIT`: 25
- `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT`: 3
- `Apache-2.0`: 2
- `MIT/Apache-2.0`: 2
- `Unlicense OR MIT`: 2
- `(MIT OR Apache-2.0) AND Unicode-3.0`: 1
- `MIT OR Apache-2.0 OR LGPL-2.1-or-later`: 1
- `MPL-2.0`: 1

## Dependencies that need attention

- **`option-ext` 0.2.0 — MPL-2.0.** Mozilla Public License 2.0 is file-level
  copyleft. The source of the MPL-covered files is available in this
  repository and in the published crate. MPL-2.0 is not on the project's
  permissive-license preferred list and is recorded as an accepted exception
  in `docs/dependencies.md`.
- **`r-efi` 6.0.0 — `MIT OR Apache-2.0 OR LGPL-2.1-or-later`.** This is an
  either/or expression. The project elects MIT; no LGPL obligation is taken.
  The notice file reproduces the MIT text and states that the crate tarball
  ships no license file.
- **`unicode-ident` 1.0.26 — `(MIT OR Apache-2.0) AND Unicode-3.0`.** The
  Unicode-3.0 terms apply to the Unicode tables. The full Unicode license is
  reproduced in the crate's notice file.
- **`aho-corasick`, `memchr` — `Unlicense OR MIT`.** The project elects MIT.

## Rust crates

The table lists every third-party crate in the resolved dependency graph.
Version-pinned notice files live in [`rust-crates/`](rust-crates/).

| Crate | Version | License (manifest) | Repository | Notice |
|---|---|---|---|---|
| `aho-corasick` | `1.1.5` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/aho-corasick) | [text](rust-crates/aho-corasick-1.1.5.txt) |
| `android_system_properties` | `0.1.6` | `MIT OR Apache-2.0` | [link](https://github.com/nical/android_system_properties) | [text](rust-crates/android_system_properties-0.1.6.txt) |
| `anyhow` | `1.0.104` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/anyhow) | [text](rust-crates/anyhow-1.0.104.txt) |
| `async-broadcast` | `0.7.2` | `MIT OR Apache-2.0` | [link](https://github.com/smol-rs/async-broadcast) | [text](rust-crates/async-broadcast-0.7.2.txt) |
| `async-channel` | `2.5.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-channel) | [text](rust-crates/async-channel-2.5.0.txt) |
| `async-executor` | `1.14.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-executor) | [text](rust-crates/async-executor-1.14.0.txt) |
| `async-io` | `2.6.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-io) | [text](rust-crates/async-io-2.6.0.txt) |
| `async-lock` | `3.4.2` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-lock) | [text](rust-crates/async-lock-3.4.2.txt) |
| `async-process` | `2.5.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-process) | [text](rust-crates/async-process-2.5.0.txt) |
| `async-recursion` | `1.2.0` | `MIT OR Apache-2.0` | [link](https://github.com/dcchut/async-recursion) | [text](rust-crates/async-recursion-1.2.0.txt) |
| `async-signal` | `0.2.14` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-signal) | [text](rust-crates/async-signal-0.2.14.txt) |
| `async-task` | `4.7.1` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-task) | [text](rust-crates/async-task-4.7.1.txt) |
| `async-trait` | `0.1.92` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/async-trait) | [text](rust-crates/async-trait-0.1.92.txt) |
| `atomic-waker` | `1.1.2` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/atomic-waker) | [text](rust-crates/atomic-waker-1.1.2.txt) |
| `atspi` | `0.30.0` | `Apache-2.0 OR MIT` | [link](https://github.com/odilia-app/atspi) | [text](rust-crates/atspi-0.30.0.txt) |
| `atspi-common` | `0.14.0` | `Apache-2.0 OR MIT` | [link](https://github.com/odilia-app/atspi) | [text](rust-crates/atspi-common-0.14.0.txt) |
| `atspi-connection` | `0.14.0` | `Apache-2.0 OR MIT` | [link](https://github.com/odilia-app/atspi/) | [text](rust-crates/atspi-connection-0.14.0.txt) |
| `atspi-proxies` | `0.14.0` | `Apache-2.0 OR MIT` | [link](https://github.com/odilia-app/atspi) | [text](rust-crates/atspi-proxies-0.14.0.txt) |
| `autocfg` | `1.5.1` | `Apache-2.0 OR MIT` | [link](https://github.com/cuviper/autocfg) | [text](rust-crates/autocfg-1.5.1.txt) |
| `base64` | `0.23.1` | `MIT OR Apache-2.0` | [link](https://github.com/marshallpierce/rust-base64) | [text](rust-crates/base64-0.23.1.txt) |
| `bitflags` | `2.13.2` | `MIT OR Apache-2.0` | [link](https://github.com/bitflags/bitflags) | [text](rust-crates/bitflags-2.13.2.txt) |
| `block-buffer` | `0.10.4` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/utils) | [text](rust-crates/block-buffer-0.10.4.txt) |
| `blocking` | `1.7.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/blocking) | [text](rust-crates/blocking-1.7.0.txt) |
| `bumpalo` | `3.20.3` | `MIT OR Apache-2.0` | [link](https://github.com/fitzgen/bumpalo) | [text](rust-crates/bumpalo-3.20.3.txt) |
| `bytes` | `1.12.1` | `MIT` | [link](https://github.com/tokio-rs/bytes) | [text](rust-crates/bytes-1.12.1.txt) |
| `cc` | `1.5.1` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/cc-rs) | [text](rust-crates/cc-1.5.1.txt) |
| `cfg-if` | `1.0.5` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/cfg-if) | [text](rust-crates/cfg-if-1.0.5.txt) |
| `chrono` | `0.4.45` | `MIT OR Apache-2.0` | [link](https://github.com/chronotope/chrono) | [text](rust-crates/chrono-0.4.45.txt) |
| `concurrent-queue` | `2.5.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/concurrent-queue) | [text](rust-crates/concurrent-queue-2.5.0.txt) |
| `core-foundation-sys` | `0.8.7` | `MIT OR Apache-2.0` | [link](https://github.com/servo/core-foundation-rs) | [text](rust-crates/core-foundation-sys-0.8.7.txt) |
| `cpufeatures` | `0.2.17` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/utils) | [text](rust-crates/cpufeatures-0.2.17.txt) |
| `crossbeam-utils` | `0.8.23` | `MIT OR Apache-2.0` | [link](https://github.com/crossbeam-rs/crossbeam) | [text](rust-crates/crossbeam-utils-0.8.23.txt) |
| `crypto-common` | `0.1.7` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/traits) | [text](rust-crates/crypto-common-0.1.7.txt) |
| `darling` | `0.24.1` | `MIT` | [link](https://github.com/TedDriggs/darling) | [text](rust-crates/darling-0.24.1.txt) |
| `darling_core` | `0.24.1` | `MIT` | [link](https://github.com/TedDriggs/darling) | [text](rust-crates/darling_core-0.24.1.txt) |
| `darling_macro` | `0.24.1` | `MIT` | [link](https://github.com/TedDriggs/darling) | [text](rust-crates/darling_macro-0.24.1.txt) |
| `digest` | `0.10.7` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/traits) | [text](rust-crates/digest-0.10.7.txt) |
| `dirs` | `6.0.0` | `MIT OR Apache-2.0` | [link](https://github.com/soc/dirs-rs) | [text](rust-crates/dirs-6.0.0.txt) |
| `dirs-sys` | `0.5.0` | `MIT OR Apache-2.0` | [link](https://github.com/dirs-dev/dirs-sys-rs) | [text](rust-crates/dirs-sys-0.5.0.txt) |
| `dyn-clone` | `1.0.20` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/dyn-clone) | [text](rust-crates/dyn-clone-1.0.20.txt) |
| `endi` | `1.1.1` | `MIT` | [link](https://github.com/zeenix/endi) | [text](rust-crates/endi-1.1.1.txt) |
| `enumflags2` | `0.7.12` | `MIT OR Apache-2.0` | [link](https://github.com/meithecatte/enumflags2) | [text](rust-crates/enumflags2-0.7.12.txt) |
| `enumflags2_derive` | `0.7.12` | `MIT OR Apache-2.0` | [link](https://github.com/meithecatte/enumflags2) | [text](rust-crates/enumflags2_derive-0.7.12.txt) |
| `equivalent` | `1.0.2` | `Apache-2.0 OR MIT` | [link](https://github.com/indexmap-rs/equivalent) | [text](rust-crates/equivalent-1.0.2.txt) |
| `errno` | `0.3.14` | `MIT OR Apache-2.0` | [link](https://github.com/lambda-fairy/rust-errno) | [text](rust-crates/errno-0.3.14.txt) |
| `event-listener` | `5.4.2` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/event-listener) | [text](rust-crates/event-listener-5.4.2.txt) |
| `event-listener-strategy` | `0.5.4` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/event-listener-strategy) | [text](rust-crates/event-listener-strategy-0.5.4.txt) |
| `fastrand` | `2.5.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/fastrand) | [text](rust-crates/fastrand-2.5.0.txt) |
| `find-msvc-tools` | `0.1.14` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/cc-rs) | [text](rust-crates/find-msvc-tools-0.1.14.txt) |
| `futures` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-0.3.34.txt) |
| `futures-channel` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-channel-0.3.34.txt) |
| `futures-core` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-core-0.3.34.txt) |
| `futures-executor` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-executor-0.3.34.txt) |
| `futures-io` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-io-0.3.34.txt) |
| `futures-lite` | `2.6.1` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/futures-lite) | [text](rust-crates/futures-lite-2.6.1.txt) |
| `futures-macro` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-macro-0.3.34.txt) |
| `futures-sink` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-sink-0.3.34.txt) |
| `futures-task` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-task-0.3.34.txt) |
| `futures-util` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-util-0.3.34.txt) |
| `generic-array` | `0.14.7` | `MIT` | [link](https://github.com/fizyk20/generic-array.git) | [text](rust-crates/generic-array-0.14.7.txt) |
| `getrandom` | `0.2.17` | `MIT OR Apache-2.0` | [link](https://github.com/rust-random/getrandom) | [text](rust-crates/getrandom-0.2.17.txt) |
| `getrandom` | `0.4.3` | `MIT OR Apache-2.0` | [link](https://github.com/rust-random/getrandom) | [text](rust-crates/getrandom-0.4.3.txt) |
| `glob` | `0.3.4` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/glob) | [text](rust-crates/glob-0.3.4.txt) |
| `hashbrown` | `0.17.1` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/hashbrown) | [text](rust-crates/hashbrown-0.17.1.txt) |
| `hermit-abi` | `0.5.3` | `MIT OR Apache-2.0` | [link](https://github.com/hermit-os/hermit-rs) | [text](rust-crates/hermit-abi-0.5.3.txt) |
| `hex` | `0.4.3` | `MIT OR Apache-2.0` | [link](https://github.com/KokaKiwi/rust-hex) | [text](rust-crates/hex-0.4.3.txt) |
| `iana-time-zone` | `0.1.65` | `MIT OR Apache-2.0` | [link](https://github.com/strawlab/iana-time-zone) | [text](rust-crates/iana-time-zone-0.1.65.txt) |
| `iana-time-zone-haiku` | `0.1.2` | `MIT OR Apache-2.0` | [link](https://github.com/strawlab/iana-time-zone) | [text](rust-crates/iana-time-zone-haiku-0.1.2.txt) |
| `ident_case` | `1.0.1` | `MIT/Apache-2.0` | [link](https://github.com/TedDriggs/ident_case) | [text](rust-crates/ident_case-1.0.1.txt) |
| `indexmap` | `2.14.2` | `Apache-2.0 OR MIT` | [link](https://github.com/indexmap-rs/indexmap) | [text](rust-crates/indexmap-2.14.2.txt) |
| `itoa` | `1.0.18` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/itoa) | [text](rust-crates/itoa-1.0.18.txt) |
| `js-sys` | `0.3.106` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys) | [text](rust-crates/js-sys-0.3.106.txt) |
| `lazy_static` | `1.5.0` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang-nursery/lazy-static.rs) | [text](rust-crates/lazy_static-1.5.0.txt) |
| `libc` | `0.2.189` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/libc) | [text](rust-crates/libc-0.2.189.txt) |
| `libredox` | `0.1.25` | `MIT` | [link](https://gitlab.redox-os.org/redox-os/libredox.git) | [text](rust-crates/libredox-0.1.25.txt) |
| `linux-raw-sys` | `0.12.1` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | [link](https://github.com/sunfishcode/linux-raw-sys) | [text](rust-crates/linux-raw-sys-0.12.1.txt) |
| `lock_api` | `0.4.14` | `MIT OR Apache-2.0` | [link](https://github.com/Amanieu/parking_lot) | [text](rust-crates/lock_api-0.4.14.txt) |
| `log` | `0.4.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/log) | [text](rust-crates/log-0.4.34.txt) |
| `matchers` | `0.2.0` | `MIT` | [link](https://github.com/hawkw/matchers) | [text](rust-crates/matchers-0.2.0.txt) |
| `memchr` | `2.8.3` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/memchr) | [text](rust-crates/memchr-2.8.3.txt) |
| `memoffset` | `0.9.1` | `MIT` | [link](https://github.com/Gilnaa/memoffset) | [text](rust-crates/memoffset-0.9.1.txt) |
| `mio` | `1.2.3` | `MIT` | [link](https://github.com/tokio-rs/mio) | [text](rust-crates/mio-1.2.3.txt) |
| `nu-ansi-term` | `0.50.3` | `MIT` | [link](https://github.com/nushell/nu-ansi-term) | [text](rust-crates/nu-ansi-term-0.50.3.txt) |
| `num-traits` | `0.2.19` | `MIT OR Apache-2.0` | [link](https://github.com/rust-num/num-traits) | [text](rust-crates/num-traits-0.2.19.txt) |
| `once_cell` | `1.21.4` | `MIT OR Apache-2.0` | [link](https://github.com/matklad/once_cell) | [text](rust-crates/once_cell-1.21.4.txt) |
| `option-ext` | `0.2.0` | `MPL-2.0` | [link](https://github.com/soc/option-ext.git) | [text](rust-crates/option-ext-0.2.0.txt) |
| `ordered-stream` | `0.2.0` | `MIT OR Apache-2.0` | [link](https://github.com/danieldg/ordered-stream) | [text](rust-crates/ordered-stream-0.2.0.txt) |
| `parking` | `2.2.1` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/parking) | [text](rust-crates/parking-2.2.1.txt) |
| `parking_lot` | `0.12.5` | `MIT OR Apache-2.0` | [link](https://github.com/Amanieu/parking_lot) | [text](rust-crates/parking_lot-0.12.5.txt) |
| `parking_lot_core` | `0.9.12` | `MIT OR Apache-2.0` | [link](https://github.com/Amanieu/parking_lot) | [text](rust-crates/parking_lot_core-0.9.12.txt) |
| `pastey` | `0.2.3` | `MIT OR Apache-2.0` | [link](https://github.com/as1100k/pastey) | [text](rust-crates/pastey-0.2.3.txt) |
| `pin-project-lite` | `0.2.17` | `Apache-2.0 OR MIT` | [link](https://github.com/taiki-e/pin-project-lite) | [text](rust-crates/pin-project-lite-0.2.17.txt) |
| `piper` | `0.2.5` | `MIT OR Apache-2.0` | [link](https://github.com/smol-rs/piper) | [text](rust-crates/piper-0.2.5.txt) |
| `polling` | `3.11.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/polling) | [text](rust-crates/polling-3.11.0.txt) |
| `proc-macro-crate` | `3.5.0` | `MIT OR Apache-2.0` | [link](https://github.com/bkchr/proc-macro-crate) | [text](rust-crates/proc-macro-crate-3.5.0.txt) |
| `proc-macro2` | `1.0.107` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/proc-macro2) | [text](rust-crates/proc-macro2-1.0.107.txt) |
| `quote` | `1.0.47` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/quote) | [text](rust-crates/quote-1.0.47.txt) |
| `r-efi` | `6.0.0` | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | [link](https://github.com/r-efi/r-efi) | [text](rust-crates/r-efi-6.0.0.txt) |
| `redox_syscall` | `0.5.18` | `MIT` | [link](https://gitlab.redox-os.org/redox-os/syscall) | [text](rust-crates/redox_syscall-0.5.18.txt) |
| `redox_users` | `0.5.3` | `MIT` | [link](https://gitlab.redox-os.org/redox-os/users) | [text](rust-crates/redox_users-0.5.3.txt) |
| `ref-cast` | `1.0.27` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/ref-cast) | [text](rust-crates/ref-cast-1.0.27.txt) |
| `ref-cast-impl` | `1.0.27` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/ref-cast) | [text](rust-crates/ref-cast-impl-1.0.27.txt) |
| `regex-automata` | `0.4.18` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/regex) | [text](rust-crates/regex-automata-0.4.18.txt) |
| `regex-syntax` | `0.8.11` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/regex) | [text](rust-crates/regex-syntax-0.8.11.txt) |
| `rmcp` | `3.6.0` | `Apache-2.0` | [link](https://github.com/modelcontextprotocol/rust-sdk/) | [text](rust-crates/rmcp-3.6.0.txt) |
| `rmcp-macros` | `3.7.0` | `Apache-2.0` | [link](https://github.com/modelcontextprotocol/rust-sdk/) | [text](rust-crates/rmcp-macros-3.7.0.txt) |
| `rullama-core` | `0.12.0` | `MIT OR Apache-2.0` | [link](https://github.com/Brainwires/rullama-framework) | [text](rust-crates/rullama-core-0.12.0.txt) |
| `rullama-permission` | `0.12.0` | `MIT OR Apache-2.0` | [link](https://github.com/Brainwires/rullama-framework) | [text](rust-crates/rullama-permission-0.12.0.txt) |
| `rullama-telemetry` | `0.12.0` | `MIT OR Apache-2.0` | [link](https://github.com/Brainwires/rullama-framework) | [text](rust-crates/rullama-telemetry-0.12.0.txt) |
| `rustix` | `1.1.5` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | [link](https://github.com/bytecodealliance/rustix) | [text](rust-crates/rustix-1.1.5.txt) |
| `rustversion` | `1.0.23` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/rustversion) | [text](rust-crates/rustversion-1.0.23.txt) |
| `schemars` | `1.2.3` | `MIT` | [link](https://github.com/GREsau/schemars) | [text](rust-crates/schemars-1.2.3.txt) |
| `schemars_derive` | `1.2.3` | `MIT` | [link](https://github.com/GREsau/schemars) | [text](rust-crates/schemars_derive-1.2.3.txt) |
| `scopeguard` | `1.2.0` | `MIT OR Apache-2.0` | [link](https://github.com/bluss/scopeguard) | [text](rust-crates/scopeguard-1.2.0.txt) |
| `serde` | `1.0.229` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/serde) | [text](rust-crates/serde-1.0.229.txt) |
| `serde_core` | `1.0.229` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/serde) | [text](rust-crates/serde_core-1.0.229.txt) |
| `serde_derive` | `1.0.229` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/serde) | [text](rust-crates/serde_derive-1.0.229.txt) |
| `serde_derive_internals` | `0.30.0` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/serde) | [text](rust-crates/serde_derive_internals-0.30.0.txt) |
| `serde_json` | `1.0.151` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/json) | [text](rust-crates/serde_json-1.0.151.txt) |
| `serde_repr` | `0.1.21` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/serde-repr) | [text](rust-crates/serde_repr-0.1.21.txt) |
| `serde_spanned` | `1.1.1` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/serde_spanned-1.1.1.txt) |
| `sha2` | `0.10.9` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/hashes) | [text](rust-crates/sha2-0.10.9.txt) |
| `sharded-slab` | `0.1.7` | `MIT` | [link](https://github.com/hawkw/sharded-slab) | [text](rust-crates/sharded-slab-0.1.7.txt) |
| `shlex` | `2.0.1` | `MIT OR Apache-2.0` | [link](https://github.com/comex/rust-shlex) | [text](rust-crates/shlex-2.0.1.txt) |
| `signal-hook-registry` | `1.4.8` | `MIT OR Apache-2.0` | [link](https://github.com/vorner/signal-hook) | [text](rust-crates/signal-hook-registry-1.4.8.txt) |
| `slab` | `0.4.12` | `MIT` | [link](https://github.com/tokio-rs/slab) | [text](rust-crates/slab-0.4.12.txt) |
| `smallvec` | `1.16.2` | `MIT OR Apache-2.0` | [link](https://github.com/servo/rust-smallvec) | [text](rust-crates/smallvec-1.16.2.txt) |
| `socket2` | `0.6.5` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/socket2) | [text](rust-crates/socket2-0.6.5.txt) |
| `static_assertions` | `1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/nvzqz/static-assertions-rs) | [text](rust-crates/static_assertions-1.1.0.txt) |
| `strsim` | `0.11.1` | `MIT` | [link](https://github.com/rapidfuzz/strsim-rs) | [text](rust-crates/strsim-0.11.1.txt) |
| `syn` | `2.0.119` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/syn) | [text](rust-crates/syn-2.0.119.txt) |
| `syn` | `3.0.6` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/syn) | [text](rust-crates/syn-3.0.6.txt) |
| `tempfile` | `3.27.0` | `MIT OR Apache-2.0` | [link](https://github.com/Stebalien/tempfile) | [text](rust-crates/tempfile-3.27.0.txt) |
| `thiserror` | `1.0.69` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/thiserror) | [text](rust-crates/thiserror-1.0.69.txt) |
| `thiserror` | `2.0.21` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/thiserror) | [text](rust-crates/thiserror-2.0.21.txt) |
| `thiserror-impl` | `1.0.69` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/thiserror) | [text](rust-crates/thiserror-impl-1.0.69.txt) |
| `thiserror-impl` | `2.0.21` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/thiserror) | [text](rust-crates/thiserror-impl-2.0.21.txt) |
| `thread_local` | `1.1.10` | `MIT OR Apache-2.0` | [link](https://github.com/Amanieu/thread_local-rs) | [text](rust-crates/thread_local-1.1.10.txt) |
| `tokio` | `1.53.1` | `MIT` | [link](https://github.com/tokio-rs/tokio) | [text](rust-crates/tokio-1.53.1.txt) |
| `tokio-macros` | `2.7.2` | `MIT` | [link](https://github.com/tokio-rs/tokio) | [text](rust-crates/tokio-macros-2.7.2.txt) |
| `tokio-stream` | `0.1.19` | `MIT` | [link](https://github.com/tokio-rs/tokio) | [text](rust-crates/tokio-stream-0.1.19.txt) |
| `tokio-util` | `0.7.19` | `MIT` | [link](https://github.com/tokio-rs/tokio) | [text](rust-crates/tokio-util-0.7.19.txt) |
| `toml` | `1.1.6+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml-1.1.6+spec-1.1.0.txt) |
| `toml_datetime` | `1.1.1+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_datetime-1.1.1+spec-1.1.0.txt) |
| `toml_edit` | `0.25.15+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_edit-0.25.15+spec-1.1.0.txt) |
| `toml_parser` | `1.1.3+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_parser-1.1.3+spec-1.1.0.txt) |
| `toml_writer` | `1.1.2+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_writer-1.1.2+spec-1.1.0.txt) |
| `tracing` | `0.1.44` | `MIT` | [link](https://github.com/tokio-rs/tracing) | [text](rust-crates/tracing-0.1.44.txt) |
| `tracing-attributes` | `0.1.31` | `MIT` | [link](https://github.com/tokio-rs/tracing) | [text](rust-crates/tracing-attributes-0.1.31.txt) |
| `tracing-core` | `0.1.36` | `MIT` | [link](https://github.com/tokio-rs/tracing) | [text](rust-crates/tracing-core-0.1.36.txt) |
| `tracing-log` | `0.2.0` | `MIT` | [link](https://github.com/tokio-rs/tracing) | [text](rust-crates/tracing-log-0.2.0.txt) |
| `tracing-subscriber` | `0.3.23` | `MIT` | [link](https://github.com/tokio-rs/tracing) | [text](rust-crates/tracing-subscriber-0.3.23.txt) |
| `typenum` | `1.20.1` | `MIT OR Apache-2.0` | [link](https://github.com/paholg/typenum) | [text](rust-crates/typenum-1.20.1.txt) |
| `uds_windows` | `1.2.1` | `MIT` | [link](https://github.com/haraldh/rust_uds_windows) | [text](rust-crates/uds_windows-1.2.1.txt) |
| `unicode-ident` | `1.0.26` | `(MIT OR Apache-2.0) AND Unicode-3.0` | [link](https://github.com/dtolnay/unicode-ident) | [text](rust-crates/unicode-ident-1.0.26.txt) |
| `uuid` | `1.26.1` | `Apache-2.0 OR MIT` | [link](https://github.com/uuid-rs/uuid) | [text](rust-crates/uuid-1.26.1.txt) |
| `valuable` | `0.1.1` | `MIT` | [link](https://github.com/tokio-rs/valuable) | [text](rust-crates/valuable-0.1.1.txt) |
| `version_check` | `0.9.5` | `MIT/Apache-2.0` | [link](https://github.com/SergioBenitez/version_check) | [text](rust-crates/version_check-0.9.5.txt) |
| `wasi` | `0.11.1+wasi-snapshot-preview1` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | [link](https://github.com/bytecodealliance/wasi) | [text](rust-crates/wasi-0.11.1+wasi-snapshot-preview1.txt) |
| `wasm-bindgen` | `0.2.129` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen) | [text](rust-crates/wasm-bindgen-0.2.129.txt) |
| `wasm-bindgen-macro` | `0.2.129` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro) | [text](rust-crates/wasm-bindgen-macro-0.2.129.txt) |
| `wasm-bindgen-macro-support` | `0.2.129` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support) | [text](rust-crates/wasm-bindgen-macro-support-0.2.129.txt) |
| `wasm-bindgen-shared` | `0.2.129` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared) | [text](rust-crates/wasm-bindgen-shared-0.2.129.txt) |
| `windows-core` | `0.62.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-core-0.62.2.txt) |
| `windows-implement` | `0.60.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-implement-0.60.2.txt) |
| `windows-interface` | `0.59.3` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-interface-0.59.3.txt) |
| `windows-link` | `0.2.1` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-link-0.2.1.txt) |
| `windows-result` | `0.4.1` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-result-0.4.1.txt) |
| `windows-strings` | `0.5.1` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-strings-0.5.1.txt) |
| `windows-sys` | `0.61.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-sys-0.61.2.txt) |
| `winnow` | `1.0.4` | `MIT` | [link](https://github.com/winnow-rs/winnow) | [text](rust-crates/winnow-1.0.4.txt) |
| `zbus` | `5.19.0` | `MIT` | [link](https://github.com/z-galaxy/zbus/) | [text](rust-crates/zbus-5.19.0.txt) |
| `zbus-lockstep` | `0.5.2` | `MIT` | [link](https://github.com/luukvanderduim/zbus-lockstep) | [text](rust-crates/zbus-lockstep-0.5.2.txt) |
| `zbus-lockstep-macros` | `0.5.2` | `MIT` | [link](https://github.com/luukvanderduim/zbus-lockstep) | [text](rust-crates/zbus-lockstep-macros-0.5.2.txt) |
| `zbus_macros` | `5.19.0` | `MIT` | [link](https://github.com/z-galaxy/zbus/) | [text](rust-crates/zbus_macros-5.19.0.txt) |
| `zbus_names` | `4.3.5` | `MIT` | [link](https://github.com/z-galaxy/zbus/) | [text](rust-crates/zbus_names-4.3.5.txt) |
| `zbus_xml` | `5.2.1` | `MIT` | [link](https://github.com/z-galaxy/zbus/) | [text](rust-crates/zbus_xml-5.2.1.txt) |
| `zcheapstr` | `1.1.0` | `MIT` | [link](https://github.com/z-galaxy/zcheapstr/) | [text](rust-crates/zcheapstr-1.1.0.txt) |
| `zmij` | `1.0.23` | `MIT` | [link](https://github.com/dtolnay/zmij) | [text](rust-crates/zmij-1.0.23.txt) |
| `zvariant` | `5.15.1` | `MIT` | [link](https://github.com/z-galaxy/zbus/) | [text](rust-crates/zvariant-5.15.1.txt) |
| `zvariant_derive` | `5.15.1` | `MIT` | [link](https://github.com/z-galaxy/zbus/) | [text](rust-crates/zvariant_derive-5.15.1.txt) |
| `zvariant_utils` | `4.2.0` | `MIT` | [link](https://github.com/z-galaxy/zbus/) | [text](rust-crates/zvariant_utils-4.2.0.txt) |

## Packages with no vendored license file

These crates declare a license in their manifest but publish no license file
in the crate tarball. Their notice files reproduce the elected license text.

- `r-efi` 6.0.0 (MIT OR Apache-2.0 OR LGPL-2.1-or-later)
- `rullama-telemetry` 0.12.0 (MIT OR Apache-2.0)
- `valuable` 0.1.1 (MIT)

## Project source

The Automatron source itself, including the Qt UI sources in `ui/` and the
Python harness sources in `Virtual_Input/`, is licensed under SACL 1.0. This
folder does not relicense any project source.
