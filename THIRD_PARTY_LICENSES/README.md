# Third-Party Licenses

Automatron is licensed under the Automatron Source-Available Commercial
License (SACL) 1.0; see [../LICENSE](../LICENSE). SACL 1.0 covers the
Licensor's original work only. Third-party components remain under their own
licenses, and this folder preserves every applicable notice and license text.

## Contents

| Path | What it covers |
|---|---|
| [`rust-crates/`](rust-crates/) | One notice file per third-party Rust crate resolved by the root `Cargo.lock` and `crates/desktop-ui/Cargo.lock`, with the license files published in that crate. |
| [`python-dependencies.md`](python-dependencies.md) | Python packages listed in `Virtual_Input/requirements.txt`. |

## How this folder was produced

The Rust index is generated from `cargo metadata --offline` against the root
workspace and `crates/desktop-ui`, so it covers both resolved lockfiles. Each
crate's notice file reproduces the license, copying, notice, and authors files
actually published inside that crate tarball, at the exact version resolved by
the lockfiles. Crates that publish no license file have their declared manifest
license recorded, with that fact stated in the file.

Run `python3 scripts/generate-third-party-licenses.py` after dependency
changes. The script reads crate tarballs from the local Cargo registry, so run
it after the dependencies have been fetched.

Dual-licensed crates are reproduced with all the license texts the crate
publishes. The project's standing election remains the MIT option for
`MIT OR Apache-2.0` crates; the extra Apache-2.0 text is preserved so the
notice is complete even if that election changes.

## License summary

- `MIT OR Apache-2.0`: 311
- `MIT`: 138
- `Apache-2.0 OR MIT`: 72
- `Unicode-3.0`: 18
- `Zlib OR Apache-2.0 OR MIT`: 17
- `Unlicense OR MIT`: 16
- `MIT/Apache-2.0`: 13
- `MPL-2.0`: 7
- `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT`: 6
- `Apache-2.0`: 5
- `MIT OR Apache-2.0 OR Zlib`: 4
- `Apache-2.0 OR ISC OR MIT`: 3
- `Apache-2.0/MIT`: 3
- `BSD-3-Clause`: 3
- `ISC`: 3
- `MIT OR Apache-2.0 OR LGPL-2.1-or-later`: 3
- `(MIT OR Apache-2.0) AND Unicode-3.0`: 2
- `BSD-3-Clause OR Apache-2.0`: 2
- `BSD-3-Clause OR MIT OR Apache-2.0`: 2
- `MIT OR Zlib OR Apache-2.0`: 2
- `Unlicense/MIT`: 2
- `Zlib`: 2
- `(Apache-2.0 OR MIT) AND BSD-3-Clause`: 1
- `0BSD OR MIT OR Apache-2.0`: 1
- `Apache-2.0 / MIT`: 1
- `Apache-2.0 AND ISC`: 1
- `Apache-2.0 AND MIT`: 1
- `Apache-2.0 WITH LLVM-exception`: 1
- `BSD-3-Clause AND MIT`: 1
- `BSD-3-Clause/MIT`: 1
- `CC0-1.0 OR MIT-0 OR Apache-2.0`: 1
- `CDLA-Permissive-2.0`: 1
- `ISC AND (Apache-2.0 OR ISC)`: 1
- `ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0)`: 1

## Dependencies that need attention

- **`option-ext` 0.2.0 — MPL-2.0.** Mozilla Public License 2.0 is file-level
  copyleft. The source of the MPL-covered files is available in this
  repository and in the published crate. MPL-2.0 is not on the project's
  permissive-license preferred list and is recorded as an accepted exception
  in `docs/development/dependencies.md`.
- **`r-efi` 6.0.0 — `MIT OR Apache-2.0 OR LGPL-2.1-or-later`.** This is an
  either/or expression. The project elects MIT; no LGPL obligation is taken.
  The notice file reproduces the MIT text and states that the crate tarball
  ships no license file.
- **`unicode-ident` 1.0.26 — `(MIT OR Apache-2.0) AND Unicode-3.0`.** The
  Unicode-3.0 terms apply to the Unicode tables. The full Unicode license is
  reproduced in the crate's notice file.
- **`aho-corasick`, `memchr` — `Unlicense OR MIT`.** The project elects MIT.

- **`aws-lc-rs` / `aws-lc-sys` — `ISC AND (Apache-2.0 OR ISC)` / `OpenSSL`.**
  The desktop UI pulls these through `reqwest` (rustls). The license files
  shipped by each crate are reproduced in full.

## Rust crates

The table lists every third-party crate in the resolved dependency graphs.
Version-pinned notice files live in [`rust-crates/`](rust-crates/).

| Crate | Version | License (manifest) | Repository | Notice |
|---|---|---|---|---|
| `adler2` | `2.0.1` | `0BSD OR MIT OR Apache-2.0` | [link](https://github.com/oyvindln/adler2) | [text](rust-crates/adler2-2.0.1.txt) |
| `aes` | `0.9.4` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/block-ciphers) | [text](rust-crates/aes-0.9.4.txt) |
| `aho-corasick` | `1.1.5` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/aho-corasick) | [text](rust-crates/aho-corasick-1.1.5.txt) |
| `alloc-no-stdlib` | `3.0.0` | `BSD-3-Clause` | [link](https://github.com/dropbox/rust-alloc-no-stdlib) | [text](rust-crates/alloc-no-stdlib-3.0.0.txt) |
| `alloc-stdlib` | `0.3.0` | `BSD-3-Clause` | [link](https://github.com/dropbox/rust-alloc-no-stdlib) | [text](rust-crates/alloc-stdlib-0.3.0.txt) |
| `android_system_properties` | `0.1.6` | `MIT OR Apache-2.0` | [link](https://github.com/nical/android_system_properties) | [text](rust-crates/android_system_properties-0.1.6.txt) |
| `android_system_properties` | `0.1.7` | `MIT OR Apache-2.0` | [link](https://github.com/nical/android_system_properties) | [text](rust-crates/android_system_properties-0.1.7.txt) |
| `anyhow` | `1.0.104` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/anyhow) | [text](rust-crates/anyhow-1.0.104.txt) |
| `anyhow` | `1.0.105` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/anyhow) | [text](rust-crates/anyhow-1.0.105.txt) |
| `apple-native-keyring-store` | `1.0.3` | `MIT OR Apache-2.0` | [link](https://github.com/open-source-cooperative/apple-native-keyring-store.git) | [text](rust-crates/apple-native-keyring-store-1.0.3.txt) |
| `async-broadcast` | `0.7.2` | `MIT OR Apache-2.0` | [link](https://github.com/smol-rs/async-broadcast) | [text](rust-crates/async-broadcast-0.7.2.txt) |
| `async-channel` | `2.5.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-channel) | [text](rust-crates/async-channel-2.5.0.txt) |
| `async-executor` | `1.14.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-executor) | [text](rust-crates/async-executor-1.14.0.txt) |
| `async-executor` | `1.14.1` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-executor) | [text](rust-crates/async-executor-1.14.1.txt) |
| `async-io` | `2.6.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-io) | [text](rust-crates/async-io-2.6.0.txt) |
| `async-lock` | `3.4.2` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-lock) | [text](rust-crates/async-lock-3.4.2.txt) |
| `async-lock` | `3.5.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-lock) | [text](rust-crates/async-lock-3.5.0.txt) |
| `async-process` | `2.5.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-process) | [text](rust-crates/async-process-2.5.0.txt) |
| `async-process` | `2.6.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-process) | [text](rust-crates/async-process-2.6.0.txt) |
| `async-recursion` | `1.2.0` | `MIT OR Apache-2.0` | [link](https://github.com/dcchut/async-recursion) | [text](rust-crates/async-recursion-1.2.0.txt) |
| `async-signal` | `0.2.14` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-signal) | [text](rust-crates/async-signal-0.2.14.txt) |
| `async-signal` | `0.2.15` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-signal) | [text](rust-crates/async-signal-0.2.15.txt) |
| `async-task` | `4.7.1` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-task) | [text](rust-crates/async-task-4.7.1.txt) |
| `async-task` | `4.8.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/async-task) | [text](rust-crates/async-task-4.8.0.txt) |
| `async-trait` | `0.1.92` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/async-trait) | [text](rust-crates/async-trait-0.1.92.txt) |
| `atk` | `0.18.2` | `MIT` | [link](https://github.com/gtk-rs/gtk3-rs) | [text](rust-crates/atk-0.18.2.txt) |
| `atk-sys` | `0.18.2` | `MIT` | [link](https://github.com/gtk-rs/gtk3-rs) | [text](rust-crates/atk-sys-0.18.2.txt) |
| `atomic-waker` | `1.1.2` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/atomic-waker) | [text](rust-crates/atomic-waker-1.1.2.txt) |
| `atspi` | `0.30.0` | `Apache-2.0 OR MIT` | [link](https://github.com/odilia-app/atspi) | [text](rust-crates/atspi-0.30.0.txt) |
| `atspi-common` | `0.14.0` | `Apache-2.0 OR MIT` | [link](https://github.com/odilia-app/atspi) | [text](rust-crates/atspi-common-0.14.0.txt) |
| `atspi-connection` | `0.14.0` | `Apache-2.0 OR MIT` | [link](https://github.com/odilia-app/atspi/) | [text](rust-crates/atspi-connection-0.14.0.txt) |
| `atspi-proxies` | `0.14.0` | `Apache-2.0 OR MIT` | [link](https://github.com/odilia-app/atspi) | [text](rust-crates/atspi-proxies-0.14.0.txt) |
| `autocfg` | `1.5.1` | `Apache-2.0 OR MIT` | [link](https://github.com/cuviper/autocfg) | [text](rust-crates/autocfg-1.5.1.txt) |
| `aws-lc-rs` | `1.18.2` | `ISC AND (Apache-2.0 OR ISC)` | [link](https://github.com/aws/aws-lc-rs) | [text](rust-crates/aws-lc-rs-1.18.2.txt) |
| `aws-lc-sys` | `0.46.0` | `ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0)` | [link](https://github.com/aws/aws-lc-rs) | [text](rust-crates/aws-lc-sys-0.46.0.txt) |
| `base64` | `0.21.7` | `MIT OR Apache-2.0` | [link](https://github.com/marshallpierce/rust-base64) | [text](rust-crates/base64-0.21.7.txt) |
| `base64` | `0.23.1` | `MIT OR Apache-2.0` | [link](https://github.com/marshallpierce/rust-base64) | [text](rust-crates/base64-0.23.1.txt) |
| `bit-set` | `0.11.1` | `Apache-2.0 OR MIT` | [link](https://github.com/contain-rs/bit-vec) | [text](rust-crates/bit-set-0.11.1.txt) |
| `bit-set` | `0.8.0` | `Apache-2.0 OR MIT` | [link](https://github.com/contain-rs/bit-set) | [text](rust-crates/bit-set-0.8.0.txt) |
| `bit-vec` | `0.10.2` | `Apache-2.0 OR MIT` | [link](https://github.com/contain-rs/bit-vec) | [text](rust-crates/bit-vec-0.10.2.txt) |
| `bit-vec` | `0.8.0` | `Apache-2.0 OR MIT` | [link](https://github.com/contain-rs/bit-vec) | [text](rust-crates/bit-vec-0.8.0.txt) |
| `bitflags` | `1.3.2` | `MIT/Apache-2.0` | [link](https://github.com/bitflags/bitflags) | [text](rust-crates/bitflags-1.3.2.txt) |
| `bitflags` | `2.13.2` | `MIT OR Apache-2.0` | [link](https://github.com/bitflags/bitflags) | [text](rust-crates/bitflags-2.13.2.txt) |
| `block-buffer` | `0.10.4` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/utils) | [text](rust-crates/block-buffer-0.10.4.txt) |
| `block-buffer` | `0.12.2` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/utils) | [text](rust-crates/block-buffer-0.12.2.txt) |
| `block-padding` | `0.4.2` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/utils) | [text](rust-crates/block-padding-0.4.2.txt) |
| `block2` | `0.6.2` | `MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/block2-0.6.2.txt) |
| `blocking` | `1.7.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/blocking) | [text](rust-crates/blocking-1.7.0.txt) |
| `brotli` | `9.1.5` | `BSD-3-Clause AND MIT` | [link](https://github.com/dropbox/rust-brotli) | [text](rust-crates/brotli-9.1.5.txt) |
| `brotli-decompressor` | `6.4.2` | `BSD-3-Clause/MIT` | [link](https://github.com/dropbox/rust-brotli-decompressor) | [text](rust-crates/brotli-decompressor-6.4.2.txt) |
| `bs58` | `0.5.1` | `MIT/Apache-2.0` | [link](https://github.com/Nullus157/bs58-rs) | [text](rust-crates/bs58-0.5.1.txt) |
| `bumpalo` | `3.20.3` | `MIT OR Apache-2.0` | [link](https://github.com/fitzgen/bumpalo) | [text](rust-crates/bumpalo-3.20.3.txt) |
| `bumpalo` | `3.20.4` | `MIT OR Apache-2.0` | [link](https://github.com/fitzgen/bumpalo) | [text](rust-crates/bumpalo-3.20.4.txt) |
| `bytemuck` | `1.25.2` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/Lokathor/bytemuck) | [text](rust-crates/bytemuck-1.25.2.txt) |
| `byteorder` | `1.5.1` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/byteorder) | [text](rust-crates/byteorder-1.5.1.txt) |
| `byteorder-lite` | `0.1.0` | `Unlicense OR MIT` | [link](https://github.com/image-rs/byteorder-lite) | [text](rust-crates/byteorder-lite-0.1.0.txt) |
| `bytes` | `1.12.1` | `MIT` | [link](https://github.com/tokio-rs/bytes) | [text](rust-crates/bytes-1.12.1.txt) |
| `bytes` | `1.12.2` | `MIT` | [link](https://github.com/tokio-rs/bytes) | [text](rust-crates/bytes-1.12.2.txt) |
| `cairo-rs` | `0.18.5` | `MIT` | [link](https://github.com/gtk-rs/gtk-rs-core) | [text](rust-crates/cairo-rs-0.18.5.txt) |
| `cairo-sys-rs` | `0.18.2` | `MIT` | [link](https://github.com/gtk-rs/gtk-rs-core) | [text](rust-crates/cairo-sys-rs-0.18.2.txt) |
| `camino` | `1.2.6` | `MIT OR Apache-2.0` | [link](https://github.com/camino-rs/camino) | [text](rust-crates/camino-1.2.6.txt) |
| `cargo-platform` | `0.1.9` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/cargo) | [text](rust-crates/cargo-platform-0.1.9.txt) |
| `cargo_metadata` | `0.19.2` | `MIT` | [link](https://github.com/oli-obk/cargo_metadata) | [text](rust-crates/cargo_metadata-0.19.2.txt) |
| `cargo_toml` | `1.0.1` | `Apache-2.0 OR MIT` | [link](https://gitlab.com/lib.rs/cargo_toml) | [text](rust-crates/cargo_toml-1.0.1.txt) |
| `cbc` | `0.2.1` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/block-modes) | [text](rust-crates/cbc-0.2.1.txt) |
| `cc` | `1.14.0` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/cc-rs) | [text](rust-crates/cc-1.14.0.txt) |
| `cc` | `1.5.1` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/cc-rs) | [text](rust-crates/cc-1.5.1.txt) |
| `cesu8` | `1.1.0` | `Apache-2.0/MIT` | [link](https://github.com/emk/cesu8-rs) | [text](rust-crates/cesu8-1.1.0.txt) |
| `cfb` | `0.14.0` | `MIT` | [link](https://github.com/mdsteele/rust-cfb) | [text](rust-crates/cfb-0.14.0.txt) |
| `cfg-expr` | `0.15.8` | `MIT OR Apache-2.0` | [link](https://github.com/EmbarkStudios/cfg-expr) | [text](rust-crates/cfg-expr-0.15.8.txt) |
| `cfg-if` | `1.0.5` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/cfg-if) | [text](rust-crates/cfg-if-1.0.5.txt) |
| `cfg_aliases` | `0.2.2` | `MIT` | [link](https://github.com/katharostech/cfg_aliases) | [text](rust-crates/cfg_aliases-0.2.2.txt) |
| `chacha20` | `0.10.2` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/stream-ciphers) | [text](rust-crates/chacha20-0.10.2.txt) |
| `chrono` | `0.4.45` | `MIT OR Apache-2.0` | [link](https://github.com/chronotope/chrono) | [text](rust-crates/chrono-0.4.45.txt) |
| `chrono` | `0.4.46` | `MIT OR Apache-2.0` | [link](https://github.com/chronotope/chrono) | [text](rust-crates/chrono-0.4.46.txt) |
| `cipher` | `0.5.2` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/traits) | [text](rust-crates/cipher-0.5.2.txt) |
| `cmake` | `0.1.58` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/cmake-rs) | [text](rust-crates/cmake-0.1.58.txt) |
| `cmov` | `0.5.4` | `Apache-2.0 OR MIT` | [link](https://github.com/RustCrypto/utils) | [text](rust-crates/cmov-0.5.4.txt) |
| `combine` | `4.6.10` | `MIT` | [link](https://github.com/Marwes/combine) | [text](rust-crates/combine-4.6.10.txt) |
| `concurrent-queue` | `2.5.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/concurrent-queue) | [text](rust-crates/concurrent-queue-2.5.0.txt) |
| `const-oid` | `0.10.3` | `Apache-2.0 OR MIT` | [link](https://github.com/RustCrypto/formats) | [text](rust-crates/const-oid-0.10.3.txt) |
| `cookie` | `0.18.4` | `MIT OR Apache-2.0` | [link](https://github.com/SergioBenitez/cookie-rs) | [text](rust-crates/cookie-0.18.4.txt) |
| `core-foundation` | `0.10.1` | `MIT OR Apache-2.0` | [link](https://github.com/servo/core-foundation-rs) | [text](rust-crates/core-foundation-0.10.1.txt) |
| `core-foundation-sys` | `0.8.7` | `MIT OR Apache-2.0` | [link](https://github.com/servo/core-foundation-rs) | [text](rust-crates/core-foundation-sys-0.8.7.txt) |
| `core-graphics` | `0.25.0` | `MIT OR Apache-2.0` | [link](https://github.com/servo/core-foundation-rs) | [text](rust-crates/core-graphics-0.25.0.txt) |
| `core-graphics-types` | `0.2.0` | `MIT OR Apache-2.0` | [link](https://github.com/servo/core-foundation-rs) | [text](rust-crates/core-graphics-types-0.2.0.txt) |
| `core_detect` | `1.0.0` | `MIT/Apache-2.0` | [link](https://github.com/thomcc/core_detect) | [text](rust-crates/core_detect-1.0.0.txt) |
| `cpubits` | `0.1.1` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/utils) | [text](rust-crates/cpubits-0.1.1.txt) |
| `cpufeatures` | `0.2.17` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/utils) | [text](rust-crates/cpufeatures-0.2.17.txt) |
| `cpufeatures` | `0.3.2` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/utils) | [text](rust-crates/cpufeatures-0.3.2.txt) |
| `crc32fast` | `1.5.6` | `MIT OR Apache-2.0` | [link](https://github.com/srijs/rust-crc32fast) | [text](rust-crates/crc32fast-1.5.6.txt) |
| `crossbeam-channel` | `0.5.17` | `MIT OR Apache-2.0` | [link](https://github.com/crossbeam-rs/crossbeam) | [text](rust-crates/crossbeam-channel-0.5.17.txt) |
| `crossbeam-utils` | `0.8.23` | `MIT OR Apache-2.0` | [link](https://github.com/crossbeam-rs/crossbeam) | [text](rust-crates/crossbeam-utils-0.8.23.txt) |
| `crypto-common` | `0.1.7` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/traits) | [text](rust-crates/crypto-common-0.1.7.txt) |
| `crypto-common` | `0.2.2` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/traits) | [text](rust-crates/crypto-common-0.2.2.txt) |
| `cssparser` | `0.37.0` | `MPL-2.0` | [link](https://github.com/servo/rust-cssparser) | [text](rust-crates/cssparser-0.37.0.txt) |
| `cssparser` | `0.38.0` | `MPL-2.0` | [link](https://github.com/servo/rust-cssparser) | [text](rust-crates/cssparser-0.38.0.txt) |
| `cssparser-macros` | `0.7.1` | `MPL-2.0` | [link](https://github.com/servo/rust-cssparser) | [text](rust-crates/cssparser-macros-0.7.1.txt) |
| `ctor` | `1.0.14` | `Apache-2.0 OR MIT` | [link](https://github.com/mmastrac/linktime) | [text](rust-crates/ctor-1.0.14.txt) |
| `ctutils` | `0.4.9` | `Apache-2.0 OR MIT` | [link](https://github.com/RustCrypto/utils) | [text](rust-crates/ctutils-0.4.9.txt) |
| `darling` | `0.24.1` | `MIT` | [link](https://github.com/TedDriggs/darling) | [text](rust-crates/darling-0.24.1.txt) |
| `darling_core` | `0.24.1` | `MIT` | [link](https://github.com/TedDriggs/darling) | [text](rust-crates/darling_core-0.24.1.txt) |
| `darling_macro` | `0.24.1` | `MIT` | [link](https://github.com/TedDriggs/darling) | [text](rust-crates/darling_macro-0.24.1.txt) |
| `dbus` | `0.9.12` | `Apache-2.0/MIT` | [link](https://github.com/diwic/dbus-rs) | [text](rust-crates/dbus-0.9.12.txt) |
| `deranged` | `0.5.9` | `MIT OR Apache-2.0` | [link](https://github.com/jhpratt/deranged) | [text](rust-crates/deranged-0.5.9.txt) |
| `derive_more` | `2.1.1` | `MIT` | [link](https://github.com/JelteF/derive_more) | [text](rust-crates/derive_more-2.1.1.txt) |
| `derive_more-impl` | `2.1.1` | `MIT` | [link](https://github.com/JelteF/derive_more) | [text](rust-crates/derive_more-impl-2.1.1.txt) |
| `digest` | `0.10.7` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/traits) | [text](rust-crates/digest-0.10.7.txt) |
| `digest` | `0.11.3` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/traits) | [text](rust-crates/digest-0.11.3.txt) |
| `dirs` | `6.0.0` | `MIT OR Apache-2.0` | [link](https://github.com/soc/dirs-rs) | [text](rust-crates/dirs-6.0.0.txt) |
| `dirs` | `7.0.0` | `MIT OR Apache-2.0` | [link](https://codeberg.org/dirs/dirs-rs) | [text](rust-crates/dirs-7.0.0.txt) |
| `dirs-sys` | `0.5.0` | `MIT OR Apache-2.0` | [link](https://github.com/dirs-dev/dirs-sys-rs) | [text](rust-crates/dirs-sys-0.5.0.txt) |
| `dispatch2` | `0.3.1` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/dispatch2-0.3.1.txt) |
| `displaydoc` | `0.2.7` | `MIT OR Apache-2.0` | [link](https://github.com/yaahc/displaydoc) | [text](rust-crates/displaydoc-0.2.7.txt) |
| `dlopen2` | `0.8.2` | `MIT` | [link](https://github.com/OpenByteDev/dlopen2) | [text](rust-crates/dlopen2-0.8.2.txt) |
| `dlopen2_derive` | `0.4.3` | `MIT` | [link](https://github.com/OpenByteDev/dlopen2) | [text](rust-crates/dlopen2_derive-0.4.3.txt) |
| `dom_query` | `0.28.0` | `MIT` | [link](https://github.com/niklak/dom_query) | [text](rust-crates/dom_query-0.28.0.txt) |
| `dom_query` | `0.30.0` | `MIT` | [link](https://github.com/niklak/dom_query) | [text](rust-crates/dom_query-0.30.0.txt) |
| `dpi` | `0.1.2` | `Apache-2.0 AND MIT` | [link](https://github.com/rust-windowing/winit) | [text](rust-crates/dpi-0.1.2.txt) |
| `dtoa` | `1.0.11` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/dtoa) | [text](rust-crates/dtoa-1.0.11.txt) |
| `dtoa-short` | `0.3.5` | `MPL-2.0` | [link](https://github.com/upsuper/dtoa-short) | [text](rust-crates/dtoa-short-0.3.5.txt) |
| `dunce` | `1.0.5` | `CC0-1.0 OR MIT-0 OR Apache-2.0` | [link](https://gitlab.com/kornelski/dunce) | [text](rust-crates/dunce-1.0.5.txt) |
| `dyn-clone` | `1.0.20` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/dyn-clone) | [text](rust-crates/dyn-clone-1.0.20.txt) |
| `embed-resource` | `3.0.12` | `MIT` | [link](https://github.com/nabijaczleweli/rust-embed-resource) | [text](rust-crates/embed-resource-3.0.12.txt) |
| `embed_plist` | `1.2.2` | `MIT OR Apache-2.0` | [link](https://github.com/nvzqz/embed-plist-rs) | [text](rust-crates/embed_plist-1.2.2.txt) |
| `encoding_rs` | `0.8.42` | `(Apache-2.0 OR MIT) AND BSD-3-Clause` | [link](https://github.com/hsivonen/encoding_rs) | [text](rust-crates/encoding_rs-0.8.42.txt) |
| `endi` | `1.1.1` | `MIT` | [link](https://github.com/zeenix/endi) | [text](rust-crates/endi-1.1.1.txt) |
| `enumflags2` | `0.7.12` | `MIT OR Apache-2.0` | [link](https://github.com/meithecatte/enumflags2) | [text](rust-crates/enumflags2-0.7.12.txt) |
| `enumflags2_derive` | `0.7.12` | `MIT OR Apache-2.0` | [link](https://github.com/meithecatte/enumflags2) | [text](rust-crates/enumflags2_derive-0.7.12.txt) |
| `equivalent` | `1.0.2` | `Apache-2.0 OR MIT` | [link](https://github.com/indexmap-rs/equivalent) | [text](rust-crates/equivalent-1.0.2.txt) |
| `equivalent` | `1.0.3` | `Apache-2.0 OR MIT` | [link](https://github.com/indexmap-rs/equivalent) | [text](rust-crates/equivalent-1.0.3.txt) |
| `erased-serde` | `0.4.11` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/erased-serde) | [text](rust-crates/erased-serde-0.4.11.txt) |
| `errno` | `0.3.14` | `MIT OR Apache-2.0` | [link](https://github.com/lambda-fairy/rust-errno) | [text](rust-crates/errno-0.3.14.txt) |
| `errno` | `0.3.15` | `MIT OR Apache-2.0` | [link](https://github.com/lambda-fairy/rust-errno) | [text](rust-crates/errno-0.3.15.txt) |
| `event-listener` | `5.4.2` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/event-listener) | [text](rust-crates/event-listener-5.4.2.txt) |
| `event-listener-strategy` | `0.5.4` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/event-listener-strategy) | [text](rust-crates/event-listener-strategy-0.5.4.txt) |
| `fastrand` | `2.5.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/fastrand) | [text](rust-crates/fastrand-2.5.0.txt) |
| `fdeflate` | `0.3.7` | `MIT OR Apache-2.0` | [link](https://github.com/image-rs/fdeflate) | [text](rust-crates/fdeflate-0.3.7.txt) |
| `field-offset` | `0.3.6` | `MIT OR Apache-2.0` | [link](https://github.com/Diggsey/rust-field-offset) | [text](rust-crates/field-offset-0.3.6.txt) |
| `find-msvc-tools` | `0.1.14` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/cc-rs) | [text](rust-crates/find-msvc-tools-0.1.14.txt) |
| `find-msvc-tools` | `0.1.18` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/cc-rs) | [text](rust-crates/find-msvc-tools-0.1.18.txt) |
| `flate2` | `1.1.11` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/flate2-rs) | [text](rust-crates/flate2-1.1.11.txt) |
| `fnv` | `1.0.7` | `Apache-2.0 / MIT` | [link](https://github.com/servo/rust-fnv) | [text](rust-crates/fnv-1.0.7.txt) |
| `foldhash` | `0.2.0` | `Zlib` | [link](https://github.com/orlp/foldhash) | [text](rust-crates/foldhash-0.2.0.txt) |
| `foreign-types` | `0.5.0` | `MIT/Apache-2.0` | [link](https://github.com/sfackler/foreign-types) | [text](rust-crates/foreign-types-0.5.0.txt) |
| `foreign-types-macros` | `0.2.4` | `MIT/Apache-2.0` | [link](https://github.com/sfackler/foreign-types) | [text](rust-crates/foreign-types-macros-0.2.4.txt) |
| `foreign-types-shared` | `0.3.1` | `MIT/Apache-2.0` | [link](https://github.com/sfackler/foreign-types) | [text](rust-crates/foreign-types-shared-0.3.1.txt) |
| `form_urlencoded` | `1.2.3` | `MIT OR Apache-2.0` | [link](https://github.com/servo/rust-url) | [text](rust-crates/form_urlencoded-1.2.3.txt) |
| `fs_extra` | `1.3.0` | `MIT` | [link](https://github.com/webdesus/fs_extra) | [text](rust-crates/fs_extra-1.3.0.txt) |
| `futures` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-0.3.34.txt) |
| `futures-channel` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-channel-0.3.34.txt) |
| `futures-core` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-core-0.3.34.txt) |
| `futures-executor` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-executor-0.3.34.txt) |
| `futures-io` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-io-0.3.34.txt) |
| `futures-lite` | `2.6.1` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/futures-lite) | [text](rust-crates/futures-lite-2.6.1.txt) |
| `futures-lite` | `2.7.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/futures-lite) | [text](rust-crates/futures-lite-2.7.0.txt) |
| `futures-macro` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-macro-0.3.34.txt) |
| `futures-sink` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-sink-0.3.34.txt) |
| `futures-task` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-task-0.3.34.txt) |
| `futures-util` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/futures-rs) | [text](rust-crates/futures-util-0.3.34.txt) |
| `gdk` | `0.18.2` | `MIT` | [link](https://github.com/gtk-rs/gtk3-rs) | [text](rust-crates/gdk-0.18.2.txt) |
| `gdk-pixbuf` | `0.18.5` | `MIT` | [link](https://github.com/gtk-rs/gtk-rs-core) | [text](rust-crates/gdk-pixbuf-0.18.5.txt) |
| `gdk-pixbuf-sys` | `0.18.0` | `MIT` | [link](https://github.com/gtk-rs/gtk-rs-core) | [text](rust-crates/gdk-pixbuf-sys-0.18.0.txt) |
| `gdk-sys` | `0.18.2` | `MIT` | [link](https://github.com/gtk-rs/gtk3-rs) | [text](rust-crates/gdk-sys-0.18.2.txt) |
| `gdkwayland-sys` | `0.18.2` | `MIT` | [link](https://github.com/gtk-rs/gtk3-rs) | [text](rust-crates/gdkwayland-sys-0.18.2.txt) |
| `gdkx11` | `0.18.2` | `MIT` | [link](https://github.com/gtk-rs/gtk3-rs) | [text](rust-crates/gdkx11-0.18.2.txt) |
| `gdkx11-sys` | `0.18.2` | `MIT` | [link](https://github.com/gtk-rs/gtk3-rs) | [text](rust-crates/gdkx11-sys-0.18.2.txt) |
| `generic-array` | `0.14.7` | `MIT` | [link](https://github.com/fizyk20/generic-array.git) | [text](rust-crates/generic-array-0.14.7.txt) |
| `gethostname` | `1.1.0` | `Apache-2.0` | [link](https://codeberg.org/swsnr/gethostname.rs.git) | [text](rust-crates/gethostname-1.1.0.txt) |
| `getrandom` | `0.2.17` | `MIT OR Apache-2.0` | [link](https://github.com/rust-random/getrandom) | [text](rust-crates/getrandom-0.2.17.txt) |
| `getrandom` | `0.3.4` | `MIT OR Apache-2.0` | [link](https://github.com/rust-random/getrandom) | [text](rust-crates/getrandom-0.3.4.txt) |
| `getrandom` | `0.4.3` | `MIT OR Apache-2.0` | [link](https://github.com/rust-random/getrandom) | [text](rust-crates/getrandom-0.4.3.txt) |
| `getrandom` | `0.4.4` | `MIT OR Apache-2.0` | [link](https://github.com/rust-random/getrandom) | [text](rust-crates/getrandom-0.4.4.txt) |
| `gio` | `0.18.4` | `MIT` | [link](https://github.com/gtk-rs/gtk-rs-core) | [text](rust-crates/gio-0.18.4.txt) |
| `gio-sys` | `0.18.1` | `MIT` | [link](https://github.com/gtk-rs/gtk-rs-core) | [text](rust-crates/gio-sys-0.18.1.txt) |
| `glib` | `0.18.5` | `MIT` | [link](https://github.com/gtk-rs/gtk-rs-core) | [text](rust-crates/glib-0.18.5.txt) |
| `glib-macros` | `0.18.5` | `MIT` | [link](https://github.com/gtk-rs/gtk-rs-core) | [text](rust-crates/glib-macros-0.18.5.txt) |
| `glib-sys` | `0.18.1` | `MIT` | [link](https://github.com/gtk-rs/gtk-rs-core) | [text](rust-crates/glib-sys-0.18.1.txt) |
| `glob` | `0.3.4` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/glob) | [text](rust-crates/glob-0.3.4.txt) |
| `global-hotkey` | `0.8.0` | `Apache-2.0 OR MIT` | [link](https://github.com/tauri-apps/global-hotkey) | [text](rust-crates/global-hotkey-0.8.0.txt) |
| `gobject-sys` | `0.18.0` | `MIT` | [link](https://github.com/gtk-rs/gtk-rs-core) | [text](rust-crates/gobject-sys-0.18.0.txt) |
| `gtk` | `0.18.2` | `MIT` | [link](https://github.com/gtk-rs/gtk3-rs) | [text](rust-crates/gtk-0.18.2.txt) |
| `gtk-sys` | `0.18.2` | `MIT` | [link](https://github.com/gtk-rs/gtk3-rs) | [text](rust-crates/gtk-sys-0.18.2.txt) |
| `gtk3-macros` | `0.18.2` | `MIT` | [link](https://github.com/gtk-rs/gtk3-rs) | [text](rust-crates/gtk3-macros-0.18.2.txt) |
| `h2` | `0.4.19` | `MIT` | [link](https://github.com/hyperium/h2) | [text](rust-crates/h2-0.4.19.txt) |
| `hashbrown` | `0.12.3` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/hashbrown) | [text](rust-crates/hashbrown-0.12.3.txt) |
| `hashbrown` | `0.17.1` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/hashbrown) | [text](rust-crates/hashbrown-0.17.1.txt) |
| `hashbrown` | `0.17.2` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/hashbrown) | [text](rust-crates/hashbrown-0.17.2.txt) |
| `heck` | `0.4.1` | `MIT OR Apache-2.0` | [link](https://github.com/withoutboats/heck) | [text](rust-crates/heck-0.4.1.txt) |
| `heck` | `0.5.0` | `MIT OR Apache-2.0` | [link](https://github.com/withoutboats/heck) | [text](rust-crates/heck-0.5.0.txt) |
| `hermit-abi` | `0.5.3` | `MIT OR Apache-2.0` | [link](https://github.com/hermit-os/hermit-rs) | [text](rust-crates/hermit-abi-0.5.3.txt) |
| `hex` | `0.4.3` | `MIT OR Apache-2.0` | [link](https://github.com/KokaKiwi/rust-hex) | [text](rust-crates/hex-0.4.3.txt) |
| `hkdf` | `0.13.0` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/KDFs/) | [text](rust-crates/hkdf-0.13.0.txt) |
| `hmac` | `0.13.0` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/MACs) | [text](rust-crates/hmac-0.13.0.txt) |
| `html5ever` | `0.39.0` | `MIT OR Apache-2.0` | [link](https://github.com/servo/html5ever) | [text](rust-crates/html5ever-0.39.0.txt) |
| `html5ever` | `0.40.1` | `MIT OR Apache-2.0` | [link](https://github.com/servo/html5ever) | [text](rust-crates/html5ever-0.40.1.txt) |
| `http` | `1.6.0` | `MIT OR Apache-2.0` | [link](https://github.com/hyperium/http) | [text](rust-crates/http-1.6.0.txt) |
| `http-body` | `1.1.0` | `MIT` | [link](https://github.com/hyperium/http-body) | [text](rust-crates/http-body-1.1.0.txt) |
| `http-body-util` | `0.1.5` | `MIT` | [link](https://github.com/hyperium/http-body) | [text](rust-crates/http-body-util-0.1.5.txt) |
| `httparse` | `1.10.1` | `MIT OR Apache-2.0` | [link](https://github.com/seanmonstar/httparse) | [text](rust-crates/httparse-1.10.1.txt) |
| `hybrid-array` | `0.4.16` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/hybrid-array) | [text](rust-crates/hybrid-array-0.4.16.txt) |
| `hyper` | `1.13.1` | `MIT` | [link](https://github.com/hyperium/hyper) | [text](rust-crates/hyper-1.13.1.txt) |
| `hyper-rustls` | `0.27.9` | `Apache-2.0 OR ISC OR MIT` | [link](https://github.com/rustls/hyper-rustls) | [text](rust-crates/hyper-rustls-0.27.9.txt) |
| `hyper-util` | `0.1.22` | `MIT` | [link](https://github.com/hyperium/hyper-util) | [text](rust-crates/hyper-util-0.1.22.txt) |
| `iana-time-zone` | `0.1.65` | `MIT OR Apache-2.0` | [link](https://github.com/strawlab/iana-time-zone) | [text](rust-crates/iana-time-zone-0.1.65.txt) |
| `iana-time-zone-haiku` | `0.1.2` | `MIT OR Apache-2.0` | [link](https://github.com/strawlab/iana-time-zone) | [text](rust-crates/iana-time-zone-haiku-0.1.2.txt) |
| `ico` | `0.6.0` | `MIT` | [link](https://github.com/mdsteele/rust-ico) | [text](rust-crates/ico-0.6.0.txt) |
| `icu_collections` | `2.4.0` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/icu_collections-2.4.0.txt) |
| `icu_locale_core` | `2.4.0` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/icu_locale_core-2.4.0.txt) |
| `icu_normalizer` | `2.4.0` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/icu_normalizer-2.4.0.txt) |
| `icu_normalizer_data` | `2.4.0` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/icu_normalizer_data-2.4.0.txt) |
| `icu_properties` | `2.4.0` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/icu_properties-2.4.0.txt) |
| `icu_properties_data` | `2.4.0` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/icu_properties_data-2.4.0.txt) |
| `icu_provider` | `2.4.0` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/icu_provider-2.4.0.txt) |
| `ident_case` | `1.0.1` | `MIT/Apache-2.0` | [link](https://github.com/TedDriggs/ident_case) | [text](rust-crates/ident_case-1.0.1.txt) |
| `idna` | `1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/servo/rust-url/) | [text](rust-crates/idna-1.1.0.txt) |
| `idna_adapter` | `1.2.2` | `Apache-2.0 OR MIT` | [link](https://github.com/hsivonen/idna_adapter) | [text](rust-crates/idna_adapter-1.2.2.txt) |
| `image` | `0.25.10` | `MIT OR Apache-2.0` | [link](https://github.com/image-rs/image) | [text](rust-crates/image-0.25.10.txt) |
| `indexmap` | `1.9.3` | `Apache-2.0 OR MIT` | [link](https://github.com/bluss/indexmap) | [text](rust-crates/indexmap-1.9.3.txt) |
| `indexmap` | `2.14.2` | `Apache-2.0 OR MIT` | [link](https://github.com/indexmap-rs/indexmap) | [text](rust-crates/indexmap-2.14.2.txt) |
| `indexmap` | `2.15.0` | `Apache-2.0 OR MIT` | [link](https://github.com/indexmap-rs/indexmap) | [text](rust-crates/indexmap-2.15.0.txt) |
| `infer` | `0.22.0` | `MIT` | [link](https://github.com/bojand/infer) | [text](rust-crates/infer-0.22.0.txt) |
| `inout` | `0.2.6` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/utils) | [text](rust-crates/inout-0.2.6.txt) |
| `ipnet` | `2.12.3` | `MIT OR Apache-2.0` | [link](https://github.com/krisprice/ipnet) | [text](rust-crates/ipnet-2.12.3.txt) |
| `itoa` | `1.0.18` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/itoa) | [text](rust-crates/itoa-1.0.18.txt) |
| `itoa` | `1.0.19` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/itoa) | [text](rust-crates/itoa-1.0.19.txt) |
| `javascriptcore-rs` | `1.1.2` | `MIT` | [link](https://github.com/tauri-apps/javascriptcore-rs) | [text](rust-crates/javascriptcore-rs-1.1.2.txt) |
| `javascriptcore-rs-sys` | `1.1.1` | `MIT` | [link](https://github.com/tauri-apps/javascriptcore-rs) | [text](rust-crates/javascriptcore-rs-sys-1.1.1.txt) |
| `jiff` | `0.2.46` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/jiff) | [text](rust-crates/jiff-0.2.46.txt) |
| `jiff` | `1.1.1` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/jiff) | [text](rust-crates/jiff-1.1.1.txt) |
| `jiff-core` | `0.1.8` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/jiff) | [text](rust-crates/jiff-core-0.1.8.txt) |
| `jiff-core` | `1.1.1` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/jiff) | [text](rust-crates/jiff-core-1.1.1.txt) |
| `jiff-static` | `0.2.46` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/jiff) | [text](rust-crates/jiff-static-0.2.46.txt) |
| `jiff-static` | `1.1.1` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/jiff) | [text](rust-crates/jiff-static-1.1.1.txt) |
| `jiff-tzdb` | `0.1.10` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/jiff) | [text](rust-crates/jiff-tzdb-0.1.10.txt) |
| `jiff-tzdb` | `1.0.0` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/jiff) | [text](rust-crates/jiff-tzdb-1.0.0.txt) |
| `jiff-tzdb-platform` | `0.1.3` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/jiff) | [text](rust-crates/jiff-tzdb-platform-0.1.3.txt) |
| `jiff-tzdb-platform` | `1.0.0` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/jiff) | [text](rust-crates/jiff-tzdb-platform-1.0.0.txt) |
| `jni` | `0.21.1` | `MIT/Apache-2.0` | [link](https://github.com/jni-rs/jni-rs) | [text](rust-crates/jni-0.21.1.txt) |
| `jni` | `0.22.4` | `MIT OR Apache-2.0` | [link](https://github.com/jni-rs/jni-rs) | [text](rust-crates/jni-0.22.4.txt) |
| `jni-macros` | `0.22.4` | `MIT OR Apache-2.0` | [link](https://github.com/jni-rs/jni-rs) | [text](rust-crates/jni-macros-0.22.4.txt) |
| `jni-sys` | `0.3.1` | `MIT OR Apache-2.0` | [link](https://github.com/jni-rs/jni-sys) | [text](rust-crates/jni-sys-0.3.1.txt) |
| `jni-sys` | `0.4.1` | `MIT OR Apache-2.0` | [link](https://github.com/jni-rs/jni-sys) | [text](rust-crates/jni-sys-0.4.1.txt) |
| `jni-sys-macros` | `0.4.1` | `MIT OR Apache-2.0` | [link](https://github.com/jni-rs/jni-sys) | [text](rust-crates/jni-sys-macros-0.4.1.txt) |
| `jobserver` | `0.1.35` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/jobserver-rs) | [text](rust-crates/jobserver-0.1.35.txt) |
| `js-sys` | `0.3.106` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys) | [text](rust-crates/js-sys-0.3.106.txt) |
| `js-sys` | `0.3.107` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys) | [text](rust-crates/js-sys-0.3.107.txt) |
| `json-patch` | `4.2.0` | `MIT/Apache-2.0` | [link](https://github.com/idubrov/json-patch) | [text](rust-crates/json-patch-4.2.0.txt) |
| `jsonptr` | `0.7.1` | `MIT OR Apache-2.0` | [link](https://github.com/chanced/jsonptr) | [text](rust-crates/jsonptr-0.7.1.txt) |
| `keyboard-types` | `0.7.0` | `MIT OR Apache-2.0` | [link](https://github.com/pyfisch/keyboard-types) | [text](rust-crates/keyboard-types-0.7.0.txt) |
| `keyboard-types` | `0.8.3` | `MIT OR Apache-2.0` | [link](https://github.com/rust-windowing/keyboard-types) | [text](rust-crates/keyboard-types-0.8.3.txt) |
| `keyring` | `4.2.0` | `MIT OR Apache-2.0` | [link](https://github.com/open-source-cooperative/keyring-rs) | [text](rust-crates/keyring-4.2.0.txt) |
| `keyring-core` | `1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/open-source-cooperative/keyring-core.git) | [text](rust-crates/keyring-core-1.1.0.txt) |
| `lazy_static` | `1.5.0` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang-nursery/lazy-static.rs) | [text](rust-crates/lazy_static-1.5.0.txt) |
| `libappindicator` | `0.9.0` | `Apache-2.0 OR MIT` |  | [text](rust-crates/libappindicator-0.9.0.txt) |
| `libappindicator-sys` | `0.9.0` | `Apache-2.0 OR MIT` |  | [text](rust-crates/libappindicator-sys-0.9.0.txt) |
| `libc` | `0.2.189` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/libc) | [text](rust-crates/libc-0.2.189.txt) |
| `libc` | `0.2.191` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/libc) | [text](rust-crates/libc-0.2.191.txt) |
| `libdbus-sys` | `0.2.7` | `Apache-2.0/MIT` | [link](https://github.com/diwic/dbus-rs) | [text](rust-crates/libdbus-sys-0.2.7.txt) |
| `libloading` | `0.7.4` | `ISC` | [link](https://github.com/nagisa/rust_libloading/) | [text](rust-crates/libloading-0.7.4.txt) |
| `libredox` | `0.1.25` | `MIT` | [link](https://gitlab.redox-os.org/redox-os/libredox.git) | [text](rust-crates/libredox-0.1.25.txt) |
| `link-section` | `0.19.4` | `Apache-2.0 OR MIT` | [link](https://github.com/mmastrac/linktime) | [text](rust-crates/link-section-0.19.4.txt) |
| `linux-raw-sys` | `0.12.1` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | [link](https://github.com/sunfishcode/linux-raw-sys) | [text](rust-crates/linux-raw-sys-0.12.1.txt) |
| `litemap` | `0.8.3` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/litemap-0.8.3.txt) |
| `lock_api` | `0.4.14` | `MIT OR Apache-2.0` | [link](https://github.com/Amanieu/parking_lot) | [text](rust-crates/lock_api-0.4.14.txt) |
| `log` | `0.4.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/log) | [text](rust-crates/log-0.4.34.txt) |
| `log` | `0.4.35` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/log) | [text](rust-crates/log-0.4.35.txt) |
| `lru-slab` | `0.1.3` | `MIT OR Apache-2.0 OR Zlib` | [link](https://github.com/Ralith/lru-slab) | [text](rust-crates/lru-slab-0.1.3.txt) |
| `markup5ever` | `0.39.0` | `MIT OR Apache-2.0` | [link](https://github.com/servo/html5ever) | [text](rust-crates/markup5ever-0.39.0.txt) |
| `markup5ever` | `0.40.0` | `MIT OR Apache-2.0` | [link](https://github.com/servo/html5ever) | [text](rust-crates/markup5ever-0.40.0.txt) |
| `matchers` | `0.2.0` | `MIT` | [link](https://github.com/hawkw/matchers) | [text](rust-crates/matchers-0.2.0.txt) |
| `memchr` | `2.8.3` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/memchr) | [text](rust-crates/memchr-2.8.3.txt) |
| `memchr` | `2.8.4` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/memchr) | [text](rust-crates/memchr-2.8.4.txt) |
| `memoffset` | `0.9.1` | `MIT` | [link](https://github.com/Gilnaa/memoffset) | [text](rust-crates/memoffset-0.9.1.txt) |
| `mime` | `0.3.18` | `MIT OR Apache-2.0` | [link](https://github.com/hyperium/mime) | [text](rust-crates/mime-0.3.18.txt) |
| `miniz_oxide` | `0.8.9` | `MIT OR Zlib OR Apache-2.0` | [link](https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide) | [text](rust-crates/miniz_oxide-0.8.9.txt) |
| `miniz_oxide` | `0.9.1` | `MIT OR Zlib OR Apache-2.0` | [link](https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide) | [text](rust-crates/miniz_oxide-0.9.1.txt) |
| `mio` | `1.2.3` | `MIT` | [link](https://github.com/tokio-rs/mio) | [text](rust-crates/mio-1.2.3.txt) |
| `mio` | `1.2.6` | `MIT` | [link](https://github.com/tokio-rs/mio) | [text](rust-crates/mio-1.2.6.txt) |
| `moxcms` | `0.8.2` | `BSD-3-Clause OR Apache-2.0` | [link](https://github.com/awxkee/moxcms.git) | [text](rust-crates/moxcms-0.8.2.txt) |
| `muda` | `0.20.0` | `Apache-2.0 OR MIT` | [link](https://github.com/tauri-apps/muda) | [text](rust-crates/muda-0.20.0.txt) |
| `multiversion_no_op` | `1.0.0` | `Apache-2.0 OR MIT` | [link](https://github.com/hsivonen/multiversion_no_op) | [text](rust-crates/multiversion_no_op-1.0.0.txt) |
| `ndk` | `0.9.0` | `MIT OR Apache-2.0` | [link](https://github.com/rust-mobile/ndk) | [text](rust-crates/ndk-0.9.0.txt) |
| `ndk-context` | `0.1.1` | `MIT OR Apache-2.0` | [link](https://github.com/rust-windowing/android-ndk-rs) | [text](rust-crates/ndk-context-0.1.1.txt) |
| `ndk-sys` | `0.6.0+11769913` | `MIT OR Apache-2.0` | [link](https://github.com/rust-mobile/ndk) | [text](rust-crates/ndk-sys-0.6.0+11769913.txt) |
| `new_debug_unreachable` | `1.0.6` | `MIT` | [link](https://github.com/mbrubeck/rust-debug-unreachable) | [text](rust-crates/new_debug_unreachable-1.0.6.txt) |
| `nu-ansi-term` | `0.50.3` | `MIT` | [link](https://github.com/nushell/nu-ansi-term) | [text](rust-crates/nu-ansi-term-0.50.3.txt) |
| `num` | `0.4.3` | `MIT OR Apache-2.0` | [link](https://github.com/rust-num/num) | [text](rust-crates/num-0.4.3.txt) |
| `num-bigint` | `0.4.8` | `MIT OR Apache-2.0` | [link](https://github.com/rust-num/num-bigint) | [text](rust-crates/num-bigint-0.4.8.txt) |
| `num-complex` | `0.4.6` | `MIT OR Apache-2.0` | [link](https://github.com/rust-num/num-complex) | [text](rust-crates/num-complex-0.4.6.txt) |
| `num-conv` | `0.2.2` | `MIT OR Apache-2.0` | [link](https://github.com/jhpratt/num-conv) | [text](rust-crates/num-conv-0.2.2.txt) |
| `num-integer` | `0.1.47` | `MIT OR Apache-2.0` | [link](https://github.com/rust-num/num-integer) | [text](rust-crates/num-integer-0.1.47.txt) |
| `num-iter` | `0.1.46` | `MIT OR Apache-2.0` | [link](https://github.com/rust-num/num-iter) | [text](rust-crates/num-iter-0.1.46.txt) |
| `num-rational` | `0.4.2` | `MIT OR Apache-2.0` | [link](https://github.com/rust-num/num-rational) | [text](rust-crates/num-rational-0.4.2.txt) |
| `num-traits` | `0.2.19` | `MIT OR Apache-2.0` | [link](https://github.com/rust-num/num-traits) | [text](rust-crates/num-traits-0.2.19.txt) |
| `num_enum` | `0.7.6` | `BSD-3-Clause OR MIT OR Apache-2.0` | [link](https://github.com/illicitonion/num_enum) | [text](rust-crates/num_enum-0.7.6.txt) |
| `num_enum_derive` | `0.7.6` | `BSD-3-Clause OR MIT OR Apache-2.0` | [link](https://github.com/illicitonion/num_enum) | [text](rust-crates/num_enum_derive-0.7.6.txt) |
| `objc2` | `0.6.5` | `MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-0.6.5.txt) |
| `objc2-app-kit` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-app-kit-0.3.2.txt) |
| `objc2-cloud-kit` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-cloud-kit-0.3.2.txt) |
| `objc2-core-data` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-core-data-0.3.2.txt) |
| `objc2-core-foundation` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-core-foundation-0.3.2.txt) |
| `objc2-core-graphics` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-core-graphics-0.3.2.txt) |
| `objc2-core-image` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-core-image-0.3.2.txt) |
| `objc2-core-location` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-core-location-0.3.2.txt) |
| `objc2-core-text` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-core-text-0.3.2.txt) |
| `objc2-encode` | `4.1.0` | `MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-encode-4.1.0.txt) |
| `objc2-exception-helper` | `0.1.1` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-exception-helper-0.1.1.txt) |
| `objc2-foundation` | `0.3.2` | `MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-foundation-0.3.2.txt) |
| `objc2-io-surface` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-io-surface-0.3.2.txt) |
| `objc2-quartz-core` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-quartz-core-0.3.2.txt) |
| `objc2-ui-kit` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-ui-kit-0.3.2.txt) |
| `objc2-user-notifications` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-user-notifications-0.3.2.txt) |
| `objc2-web-kit` | `0.3.2` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/madsmtm/objc2) | [text](rust-crates/objc2-web-kit-0.3.2.txt) |
| `once_cell` | `1.21.4` | `MIT OR Apache-2.0` | [link](https://github.com/matklad/once_cell) | [text](rust-crates/once_cell-1.21.4.txt) |
| `openssl-probe` | `0.2.1` | `MIT OR Apache-2.0` | [link](https://github.com/rustls/openssl-probe) | [text](rust-crates/openssl-probe-0.2.1.txt) |
| `option-ext` | `0.2.0` | `MPL-2.0` | [link](https://github.com/soc/option-ext.git) | [text](rust-crates/option-ext-0.2.0.txt) |
| `ordered-stream` | `0.2.0` | `MIT OR Apache-2.0` | [link](https://github.com/danieldg/ordered-stream) | [text](rust-crates/ordered-stream-0.2.0.txt) |
| `pango` | `0.18.3` | `MIT` | [link](https://github.com/gtk-rs/gtk-rs-core) | [text](rust-crates/pango-0.18.3.txt) |
| `pango-sys` | `0.18.0` | `MIT` | [link](https://github.com/gtk-rs/gtk-rs-core) | [text](rust-crates/pango-sys-0.18.0.txt) |
| `parking` | `2.2.1` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/parking) | [text](rust-crates/parking-2.2.1.txt) |
| `parking_lot` | `0.12.5` | `MIT OR Apache-2.0` | [link](https://github.com/Amanieu/parking_lot) | [text](rust-crates/parking_lot-0.12.5.txt) |
| `parking_lot_core` | `0.9.12` | `MIT OR Apache-2.0` | [link](https://github.com/Amanieu/parking_lot) | [text](rust-crates/parking_lot_core-0.9.12.txt) |
| `pastey` | `0.2.3` | `MIT OR Apache-2.0` | [link](https://github.com/as1100k/pastey) | [text](rust-crates/pastey-0.2.3.txt) |
| `percent-encoding` | `2.3.2` | `MIT OR Apache-2.0` | [link](https://github.com/servo/rust-url/) | [text](rust-crates/percent-encoding-2.3.2.txt) |
| `phf` | `0.13.1` | `MIT` | [link](https://github.com/rust-phf/rust-phf) | [text](rust-crates/phf-0.13.1.txt) |
| `phf` | `0.14.0` | `MIT` | [link](https://github.com/rust-phf/rust-phf) | [text](rust-crates/phf-0.14.0.txt) |
| `phf_codegen` | `0.13.1` | `MIT` | [link](https://github.com/rust-phf/rust-phf) | [text](rust-crates/phf_codegen-0.13.1.txt) |
| `phf_codegen` | `0.14.0` | `MIT` | [link](https://github.com/rust-phf/rust-phf) | [text](rust-crates/phf_codegen-0.14.0.txt) |
| `phf_generator` | `0.13.1` | `MIT` | [link](https://github.com/rust-phf/rust-phf) | [text](rust-crates/phf_generator-0.13.1.txt) |
| `phf_generator` | `0.14.0` | `MIT` | [link](https://github.com/rust-phf/rust-phf) | [text](rust-crates/phf_generator-0.14.0.txt) |
| `phf_macros` | `0.13.1` | `MIT` | [link](https://github.com/rust-phf/rust-phf) | [text](rust-crates/phf_macros-0.13.1.txt) |
| `phf_macros` | `0.14.0` | `MIT` | [link](https://github.com/rust-phf/rust-phf) | [text](rust-crates/phf_macros-0.14.0.txt) |
| `phf_shared` | `0.13.1` | `MIT` | [link](https://github.com/rust-phf/rust-phf) | [text](rust-crates/phf_shared-0.13.1.txt) |
| `phf_shared` | `0.14.0` | `MIT` | [link](https://github.com/rust-phf/rust-phf) | [text](rust-crates/phf_shared-0.14.0.txt) |
| `pin-project-lite` | `0.2.17` | `Apache-2.0 OR MIT` | [link](https://github.com/taiki-e/pin-project-lite) | [text](rust-crates/pin-project-lite-0.2.17.txt) |
| `pin-project-lite` | `0.2.19` | `Apache-2.0 OR MIT` | [link](https://github.com/taiki-e/pin-project-lite) | [text](rust-crates/pin-project-lite-0.2.19.txt) |
| `piper` | `0.2.5` | `MIT OR Apache-2.0` | [link](https://github.com/smol-rs/piper) | [text](rust-crates/piper-0.2.5.txt) |
| `pkg-config` | `0.3.34` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/pkg-config-rs) | [text](rust-crates/pkg-config-0.3.34.txt) |
| `plist` | `1.10.5` | `MIT` | [link](https://github.com/ebarnard/rust-plist/) | [text](rust-crates/plist-1.10.5.txt) |
| `png` | `0.18.1` | `MIT OR Apache-2.0` | [link](https://github.com/image-rs/image-png) | [text](rust-crates/png-0.18.1.txt) |
| `polling` | `3.11.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/polling) | [text](rust-crates/polling-3.11.0.txt) |
| `polling` | `3.12.0` | `Apache-2.0 OR MIT` | [link](https://github.com/smol-rs/polling) | [text](rust-crates/polling-3.12.0.txt) |
| `portable-atomic` | `1.15.0` | `Apache-2.0 OR MIT` | [link](https://github.com/taiki-e/portable-atomic) | [text](rust-crates/portable-atomic-1.15.0.txt) |
| `portable-atomic-util` | `0.2.8` | `Apache-2.0 OR MIT` | [link](https://github.com/taiki-e/portable-atomic-util) | [text](rust-crates/portable-atomic-util-0.2.8.txt) |
| `potential_utf` | `0.1.6` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/potential_utf-0.1.6.txt) |
| `powerfmt` | `0.2.1` | `MIT OR Apache-2.0` | [link](https://github.com/jhpratt/powerfmt) | [text](rust-crates/powerfmt-0.2.1.txt) |
| `precomputed-hash` | `0.1.1` | `MIT` | [link](https://github.com/emilio/precomputed-hash) | [text](rust-crates/precomputed-hash-0.1.1.txt) |
| `proc-macro-crate` | `1.3.1` | `MIT OR Apache-2.0` | [link](https://github.com/bkchr/proc-macro-crate) | [text](rust-crates/proc-macro-crate-1.3.1.txt) |
| `proc-macro-crate` | `2.0.2` | `MIT OR Apache-2.0` | [link](https://github.com/bkchr/proc-macro-crate) | [text](rust-crates/proc-macro-crate-2.0.2.txt) |
| `proc-macro-crate` | `3.5.0` | `MIT OR Apache-2.0` | [link](https://github.com/bkchr/proc-macro-crate) | [text](rust-crates/proc-macro-crate-3.5.0.txt) |
| `proc-macro-error` | `1.0.4` | `MIT OR Apache-2.0` | [link](https://gitlab.com/CreepySkeleton/proc-macro-error) | [text](rust-crates/proc-macro-error-1.0.4.txt) |
| `proc-macro-error-attr` | `1.0.4` | `MIT OR Apache-2.0` | [link](https://gitlab.com/CreepySkeleton/proc-macro-error) | [text](rust-crates/proc-macro-error-attr-1.0.4.txt) |
| `proc-macro2` | `1.0.107` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/proc-macro2) | [text](rust-crates/proc-macro2-1.0.107.txt) |
| `pxfm` | `0.2.1` | `BSD-3-Clause OR Apache-2.0` | [link](https://github.com/awxkee/pxfm) | [text](rust-crates/pxfm-0.2.1.txt) |
| `quick-xml` | `0.42.0` | `MIT` | [link](https://github.com/tafia/quick-xml) | [text](rust-crates/quick-xml-0.42.0.txt) |
| `quinn` | `0.11.12` | `MIT OR Apache-2.0` | [link](https://github.com/quinn-rs/quinn) | [text](rust-crates/quinn-0.11.12.txt) |
| `quinn-proto` | `0.11.19` | `MIT OR Apache-2.0` | [link](https://github.com/quinn-rs/quinn) | [text](rust-crates/quinn-proto-0.11.19.txt) |
| `quinn-udp` | `0.5.16` | `MIT OR Apache-2.0` | [link](https://github.com/quinn-rs/quinn) | [text](rust-crates/quinn-udp-0.5.16.txt) |
| `quote` | `1.0.47` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/quote) | [text](rust-crates/quote-1.0.47.txt) |
| `r-efi` | `5.3.0` | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | [link](https://github.com/r-efi/r-efi) | [text](rust-crates/r-efi-5.3.0.txt) |
| `r-efi` | `6.0.0` | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | [link](https://github.com/r-efi/r-efi) | [text](rust-crates/r-efi-6.0.0.txt) |
| `r-efi` | `7.2.0` | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | [link](https://github.com/r-efi/r-efi) | [text](rust-crates/r-efi-7.2.0.txt) |
| `rand` | `0.10.4` | `MIT OR Apache-2.0` | [link](https://github.com/rust-random/rand) | [text](rust-crates/rand-0.10.4.txt) |
| `rand_core` | `0.10.1` | `MIT OR Apache-2.0` | [link](https://github.com/rust-random/rand_core) | [text](rust-crates/rand_core-0.10.1.txt) |
| `rand_pcg` | `0.10.3` | `MIT OR Apache-2.0` | [link](https://github.com/rust-random/rngs) | [text](rust-crates/rand_pcg-0.10.3.txt) |
| `raw-window-handle` | `0.6.2` | `MIT OR Apache-2.0 OR Zlib` | [link](https://github.com/rust-windowing/raw-window-handle) | [text](rust-crates/raw-window-handle-0.6.2.txt) |
| `redox_syscall` | `0.5.18` | `MIT` | [link](https://gitlab.redox-os.org/redox-os/syscall) | [text](rust-crates/redox_syscall-0.5.18.txt) |
| `redox_users` | `0.5.3` | `MIT` | [link](https://gitlab.redox-os.org/redox-os/users) | [text](rust-crates/redox_users-0.5.3.txt) |
| `ref-cast` | `1.0.27` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/ref-cast) | [text](rust-crates/ref-cast-1.0.27.txt) |
| `ref-cast-impl` | `1.0.27` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/ref-cast) | [text](rust-crates/ref-cast-impl-1.0.27.txt) |
| `regex` | `1.13.2` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/regex) | [text](rust-crates/regex-1.13.2.txt) |
| `regex-automata` | `0.4.18` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/regex) | [text](rust-crates/regex-automata-0.4.18.txt) |
| `regex-automata` | `0.4.19` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/regex) | [text](rust-crates/regex-automata-0.4.19.txt) |
| `regex-syntax` | `0.8.11` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/regex) | [text](rust-crates/regex-syntax-0.8.11.txt) |
| `regex-syntax` | `0.8.12` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/regex) | [text](rust-crates/regex-syntax-0.8.12.txt) |
| `reqwest` | `0.13.5` | `MIT OR Apache-2.0` | [link](https://github.com/seanmonstar/reqwest) | [text](rust-crates/reqwest-0.13.5.txt) |
| `ring` | `0.17.14` | `Apache-2.0 AND ISC` | [link](https://github.com/briansmith/ring) | [text](rust-crates/ring-0.17.14.txt) |
| `rmcp` | `3.6.0` | `Apache-2.0` | [link](https://github.com/modelcontextprotocol/rust-sdk/) | [text](rust-crates/rmcp-3.6.0.txt) |
| `rmcp-macros` | `3.7.0` | `Apache-2.0` | [link](https://github.com/modelcontextprotocol/rust-sdk/) | [text](rust-crates/rmcp-macros-3.7.0.txt) |
| `rullama-core` | `0.12.0` | `MIT OR Apache-2.0` | [link](https://github.com/Brainwires/rullama-framework) | [text](rust-crates/rullama-core-0.12.0.txt) |
| `rullama-permission` | `0.12.0` | `MIT OR Apache-2.0` | [link](https://github.com/Brainwires/rullama-framework) | [text](rust-crates/rullama-permission-0.12.0.txt) |
| `rullama-telemetry` | `0.12.0` | `MIT OR Apache-2.0` | [link](https://github.com/Brainwires/rullama-framework) | [text](rust-crates/rullama-telemetry-0.12.0.txt) |
| `rustc-hash` | `2.1.4` | `Apache-2.0 OR MIT` | [link](https://github.com/rust-lang/rustc-hash) | [text](rust-crates/rustc-hash-2.1.4.txt) |
| `rustc_version` | `0.4.1` | `MIT OR Apache-2.0` | [link](https://github.com/djc/rustc-version-rs) | [text](rust-crates/rustc_version-0.4.1.txt) |
| `rustix` | `1.1.5` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | [link](https://github.com/bytecodealliance/rustix) | [text](rust-crates/rustix-1.1.5.txt) |
| `rustix` | `1.1.6` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | [link](https://github.com/bytecodealliance/rustix) | [text](rust-crates/rustix-1.1.6.txt) |
| `rustls` | `0.23.45` | `Apache-2.0 OR ISC OR MIT` | [link](https://github.com/rustls/rustls) | [text](rust-crates/rustls-0.23.45.txt) |
| `rustls-native-certs` | `0.8.4` | `Apache-2.0 OR ISC OR MIT` | [link](https://github.com/rustls/rustls-native-certs) | [text](rust-crates/rustls-native-certs-0.8.4.txt) |
| `rustls-pki-types` | `1.15.1` | `MIT OR Apache-2.0` | [link](https://github.com/rustls/pki-types) | [text](rust-crates/rustls-pki-types-1.15.1.txt) |
| `rustls-platform-verifier` | `0.7.1` | `MIT OR Apache-2.0` | [link](https://github.com/rustls/rustls-platform-verifier) | [text](rust-crates/rustls-platform-verifier-0.7.1.txt) |
| `rustls-platform-verifier-android` | `0.2.0` | `MIT OR Apache-2.0` | [link](https://github.com/rustls/rustls-platform-verifier) | [text](rust-crates/rustls-platform-verifier-android-0.2.0.txt) |
| `rustls-webpki` | `0.103.15` | `ISC` | [link](https://github.com/rustls/webpki) | [text](rust-crates/rustls-webpki-0.103.15.txt) |
| `rustversion` | `1.0.23` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/rustversion) | [text](rust-crates/rustversion-1.0.23.txt) |
| `same-file` | `1.0.6` | `Unlicense/MIT` | [link](https://github.com/BurntSushi/same-file) | [text](rust-crates/same-file-1.0.6.txt) |
| `schannel` | `0.1.29` | `MIT` | [link](https://github.com/steffengy/schannel-rs) | [text](rust-crates/schannel-0.1.29.txt) |
| `schemars` | `0.8.22` | `MIT` | [link](https://github.com/GREsau/schemars) | [text](rust-crates/schemars-0.8.22.txt) |
| `schemars` | `0.9.0` | `MIT` | [link](https://github.com/GREsau/schemars) | [text](rust-crates/schemars-0.9.0.txt) |
| `schemars` | `1.2.3` | `MIT` | [link](https://github.com/GREsau/schemars) | [text](rust-crates/schemars-1.2.3.txt) |
| `schemars_derive` | `0.8.22` | `MIT` | [link](https://github.com/GREsau/schemars) | [text](rust-crates/schemars_derive-0.8.22.txt) |
| `schemars_derive` | `1.2.3` | `MIT` | [link](https://github.com/GREsau/schemars) | [text](rust-crates/schemars_derive-1.2.3.txt) |
| `scopeguard` | `1.2.0` | `MIT OR Apache-2.0` | [link](https://github.com/bluss/scopeguard) | [text](rust-crates/scopeguard-1.2.0.txt) |
| `secret-service` | `5.2.0` | `MIT OR Apache-2.0` | [link](https://github.com/hwchen/secret-service-rs.git) | [text](rust-crates/secret-service-5.2.0.txt) |
| `security-framework` | `3.7.0` | `MIT OR Apache-2.0` | [link](https://github.com/kornelski/rust-security-framework) | [text](rust-crates/security-framework-3.7.0.txt) |
| `security-framework-sys` | `2.17.0` | `MIT OR Apache-2.0` | [link](https://github.com/kornelski/rust-security-framework) | [text](rust-crates/security-framework-sys-2.17.0.txt) |
| `selectors` | `0.38.0` | `MPL-2.0` | [link](https://github.com/servo/stylo) | [text](rust-crates/selectors-0.38.0.txt) |
| `selectors` | `0.41.0` | `MPL-2.0` | [link](https://github.com/servo/stylo) | [text](rust-crates/selectors-0.41.0.txt) |
| `semver` | `1.0.28` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/semver) | [text](rust-crates/semver-1.0.28.txt) |
| `serde` | `1.0.229` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/serde) | [text](rust-crates/serde-1.0.229.txt) |
| `serde` | `1.0.230` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/serde) | [text](rust-crates/serde-1.0.230.txt) |
| `serde-untagged` | `0.1.9` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/serde-untagged) | [text](rust-crates/serde-untagged-0.1.9.txt) |
| `serde_core` | `1.0.229` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/serde) | [text](rust-crates/serde_core-1.0.229.txt) |
| `serde_core` | `1.0.230` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/serde) | [text](rust-crates/serde_core-1.0.230.txt) |
| `serde_derive` | `1.0.229` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/serde) | [text](rust-crates/serde_derive-1.0.229.txt) |
| `serde_derive` | `1.0.230` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/serde) | [text](rust-crates/serde_derive-1.0.230.txt) |
| `serde_derive_internals` | `0.29.1` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/serde) | [text](rust-crates/serde_derive_internals-0.29.1.txt) |
| `serde_derive_internals` | `0.30.0` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/serde) | [text](rust-crates/serde_derive_internals-0.30.0.txt) |
| `serde_json` | `1.0.151` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/json) | [text](rust-crates/serde_json-1.0.151.txt) |
| `serde_json` | `1.0.157` | `MIT OR Apache-2.0` | [link](https://github.com/serde-rs/json) | [text](rust-crates/serde_json-1.0.157.txt) |
| `serde_repr` | `0.1.21` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/serde-repr) | [text](rust-crates/serde_repr-0.1.21.txt) |
| `serde_spanned` | `0.6.9` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/serde_spanned-0.6.9.txt) |
| `serde_spanned` | `1.1.1` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/serde_spanned-1.1.1.txt) |
| `serde_spanned` | `1.1.3` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/serde_spanned-1.1.3.txt) |
| `serde_with` | `3.25.0` | `MIT OR Apache-2.0` | [link](https://github.com/jonasbb/serde_with/) | [text](rust-crates/serde_with-3.25.0.txt) |
| `serde_with_macros` | `3.25.0` | `MIT OR Apache-2.0` | [link](https://github.com/jonasbb/serde_with/) | [text](rust-crates/serde_with_macros-3.25.0.txt) |
| `serialize-to-javascript` | `0.1.2` | `MIT OR Apache-2.0` | [link](https://github.com/chippers/serialize-to-javascript) | [text](rust-crates/serialize-to-javascript-0.1.2.txt) |
| `serialize-to-javascript-impl` | `0.1.2` | `MIT OR Apache-2.0` | [link](https://github.com/chippers/serialize-to-javascript) | [text](rust-crates/serialize-to-javascript-impl-0.1.2.txt) |
| `servo_arc` | `0.4.3` | `MIT OR Apache-2.0` | [link](https://github.com/servo/stylo) | [text](rust-crates/servo_arc-0.4.3.txt) |
| `servo_arc` | `0.5.0` | `MIT OR Apache-2.0` | [link](https://github.com/servo/stylo) | [text](rust-crates/servo_arc-0.5.0.txt) |
| `sha2` | `0.10.9` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/hashes) | [text](rust-crates/sha2-0.10.9.txt) |
| `sha2` | `0.11.3` | `MIT OR Apache-2.0` | [link](https://github.com/RustCrypto/hashes) | [text](rust-crates/sha2-0.11.3.txt) |
| `sharded-slab` | `0.1.7` | `MIT` | [link](https://github.com/hawkw/sharded-slab) | [text](rust-crates/sharded-slab-0.1.7.txt) |
| `shlex` | `2.0.1` | `MIT OR Apache-2.0` | [link](https://github.com/comex/rust-shlex) | [text](rust-crates/shlex-2.0.1.txt) |
| `signal-hook-registry` | `1.4.8` | `MIT OR Apache-2.0` | [link](https://github.com/vorner/signal-hook) | [text](rust-crates/signal-hook-registry-1.4.8.txt) |
| `signal-hook-registry` | `1.4.9` | `MIT OR Apache-2.0` | [link](https://github.com/vorner/signal-hook) | [text](rust-crates/signal-hook-registry-1.4.9.txt) |
| `simd-adler32` | `0.3.10` | `MIT` | [link](https://github.com/mcountryman/simd-adler32) | [text](rust-crates/simd-adler32-0.3.10.txt) |
| `simd_cesu8` | `1.2.0` | `Apache-2.0 OR MIT` | [link](https://github.com/seancroach/simd_cesu8) | [text](rust-crates/simd_cesu8-1.2.0.txt) |
| `simdutf8` | `0.1.5` | `MIT OR Apache-2.0` | [link](https://github.com/rusticstuff/simdutf8) | [text](rust-crates/simdutf8-0.1.5.txt) |
| `siphasher` | `1.0.5` | `MIT OR Apache-2.0` | [link](https://github.com/jedisct1/rust-siphash) | [text](rust-crates/siphasher-1.0.5.txt) |
| `slab` | `0.4.12` | `MIT` | [link](https://github.com/tokio-rs/slab) | [text](rust-crates/slab-0.4.12.txt) |
| `smallvec` | `1.16.2` | `MIT OR Apache-2.0` | [link](https://github.com/servo/rust-smallvec) | [text](rust-crates/smallvec-1.16.2.txt) |
| `smallvec` | `1.16.6` | `MIT OR Apache-2.0` | [link](https://github.com/smallvec/smallvec) | [text](rust-crates/smallvec-1.16.6.txt) |
| `socket2` | `0.6.5` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/socket2) | [text](rust-crates/socket2-0.6.5.txt) |
| `socket2` | `0.6.7` | `MIT OR Apache-2.0` | [link](https://github.com/rust-lang/socket2) | [text](rust-crates/socket2-0.6.7.txt) |
| `softbuffer` | `0.4.8` | `MIT OR Apache-2.0` | [link](https://github.com/rust-windowing/softbuffer) | [text](rust-crates/softbuffer-0.4.8.txt) |
| `soup3` | `0.5.0` | `MIT` | [link](https://gitlab.gnome.org/World/Rust/soup3-rs) | [text](rust-crates/soup3-0.5.0.txt) |
| `soup3-sys` | `0.5.0` | `MIT` | [link](https://gitlab.gnome.org/World/Rust/soup3-rs) | [text](rust-crates/soup3-sys-0.5.0.txt) |
| `stable_deref_trait` | `1.2.1` | `MIT OR Apache-2.0` | [link](https://github.com/storyyeller/stable_deref_trait) | [text](rust-crates/stable_deref_trait-1.2.1.txt) |
| `static_assertions` | `1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/nvzqz/static-assertions-rs) | [text](rust-crates/static_assertions-1.1.0.txt) |
| `static_vcruntime` | `3.0.0` | `MIT OR Apache-2.0 OR Zlib` | [link](https://github.com/ChrisDenton/static_vcruntime) | [text](rust-crates/static_vcruntime-3.0.0.txt) |
| `string_cache` | `0.11.0` | `MIT OR Apache-2.0` | [link](https://github.com/servo/string-cache) | [text](rust-crates/string_cache-0.11.0.txt) |
| `string_cache` | `0.9.0` | `MIT OR Apache-2.0` | [link](https://github.com/servo/string-cache) | [text](rust-crates/string_cache-0.9.0.txt) |
| `string_cache_codegen` | `0.11.2` | `MIT OR Apache-2.0` | [link](https://github.com/servo/string-cache) | [text](rust-crates/string_cache_codegen-0.11.2.txt) |
| `string_cache_codegen` | `0.6.1` | `MIT OR Apache-2.0` | [link](https://github.com/servo/string-cache) | [text](rust-crates/string_cache_codegen-0.6.1.txt) |
| `strsim` | `0.11.1` | `MIT` | [link](https://github.com/rapidfuzz/strsim-rs) | [text](rust-crates/strsim-0.11.1.txt) |
| `subtle` | `2.6.1` | `BSD-3-Clause` | [link](https://github.com/dalek-cryptography/subtle) | [text](rust-crates/subtle-2.6.1.txt) |
| `swift-rs` | `1.0.9` | `MIT OR Apache-2.0` | [link](https://github.com/Brendonovich/swift-rs) | [text](rust-crates/swift-rs-1.0.9.txt) |
| `syn` | `1.0.109` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/syn) | [text](rust-crates/syn-1.0.109.txt) |
| `syn` | `2.0.119` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/syn) | [text](rust-crates/syn-2.0.119.txt) |
| `syn` | `3.0.10` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/syn) | [text](rust-crates/syn-3.0.10.txt) |
| `syn` | `3.0.6` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/syn) | [text](rust-crates/syn-3.0.6.txt) |
| `sync_wrapper` | `1.0.3` | `Apache-2.0` | [link](https://github.com/Actyx/sync_wrapper) | [text](rust-crates/sync_wrapper-1.0.3.txt) |
| `synstructure` | `0.14.0` | `MIT` | [link](https://github.com/mystor/synstructure) | [text](rust-crates/synstructure-0.14.0.txt) |
| `system-configuration` | `0.8.0` | `MIT OR Apache-2.0` | [link](https://github.com/mullvad/system-configuration-rs) | [text](rust-crates/system-configuration-0.8.0.txt) |
| `system-configuration-sys` | `0.6.0` | `MIT OR Apache-2.0` | [link](https://github.com/mullvad/system-configuration-rs) | [text](rust-crates/system-configuration-sys-0.6.0.txt) |
| `system-deps` | `6.2.2` | `MIT OR Apache-2.0` | [link](https://github.com/gdesmott/system-deps) | [text](rust-crates/system-deps-6.2.2.txt) |
| `tao` | `0.37.3` | `Apache-2.0` | [link](https://github.com/tauri-apps/tao) | [text](rust-crates/tao-0.37.3.txt) |
| `tao-macros` | `0.1.4` | `MIT OR Apache-2.0` | [link](https://github.com/tauri-apps/tao) | [text](rust-crates/tao-macros-0.1.4.txt) |
| `target-lexicon` | `0.12.16` | `Apache-2.0 WITH LLVM-exception` | [link](https://github.com/bytecodealliance/target-lexicon) | [text](rust-crates/target-lexicon-0.12.16.txt) |
| `tauri` | `2.12.7` | `Apache-2.0 OR MIT` | [link](https://github.com/tauri-apps/tauri) | [text](rust-crates/tauri-2.12.7.txt) |
| `tauri-build` | `2.7.6` | `Apache-2.0 OR MIT` | [link](https://github.com/tauri-apps/tauri) | [text](rust-crates/tauri-build-2.7.6.txt) |
| `tauri-codegen` | `2.7.6` | `Apache-2.0 OR MIT` | [link](https://github.com/tauri-apps/tauri) | [text](rust-crates/tauri-codegen-2.7.6.txt) |
| `tauri-macros` | `2.7.6` | `Apache-2.0 OR MIT` | [link](https://github.com/tauri-apps/tauri) | [text](rust-crates/tauri-macros-2.7.6.txt) |
| `tauri-plugin` | `2.7.4` | `Apache-2.0 OR MIT` | [link](https://github.com/tauri-apps/tauri) | [text](rust-crates/tauri-plugin-2.7.4.txt) |
| `tauri-plugin-global-shortcut` | `2.4.1` | `Apache-2.0 OR MIT` | [link](https://github.com/tauri-apps/plugins-workspace) | [text](rust-crates/tauri-plugin-global-shortcut-2.4.1.txt) |
| `tauri-plugin-single-instance` | `2.5.5` | `Apache-2.0 OR MIT` | [link](https://github.com/tauri-apps/plugins-workspace) | [text](rust-crates/tauri-plugin-single-instance-2.5.5.txt) |
| `tauri-runtime` | `2.12.4` | `Apache-2.0 OR MIT` | [link](https://github.com/tauri-apps/tauri) | [text](rust-crates/tauri-runtime-2.12.4.txt) |
| `tauri-runtime-wry` | `2.12.5` | `Apache-2.0 OR MIT` | [link](https://github.com/tauri-apps/tauri) | [text](rust-crates/tauri-runtime-wry-2.12.5.txt) |
| `tauri-utils` | `2.10.4` | `Apache-2.0 OR MIT` | [link](https://github.com/tauri-apps/tauri) | [text](rust-crates/tauri-utils-2.10.4.txt) |
| `tauri-winres` | `0.3.7` | `MIT` | [link](https://github.com/tauri-apps/winres) | [text](rust-crates/tauri-winres-0.3.7.txt) |
| `tempfile` | `3.27.0` | `MIT OR Apache-2.0` | [link](https://github.com/Stebalien/tempfile) | [text](rust-crates/tempfile-3.27.0.txt) |
| `tendril` | `0.5.1` | `MIT OR Apache-2.0` | [link](https://github.com/servo/html5ever) | [text](rust-crates/tendril-0.5.1.txt) |
| `thiserror` | `1.0.69` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/thiserror) | [text](rust-crates/thiserror-1.0.69.txt) |
| `thiserror` | `2.0.21` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/thiserror) | [text](rust-crates/thiserror-2.0.21.txt) |
| `thiserror-impl` | `1.0.69` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/thiserror) | [text](rust-crates/thiserror-impl-1.0.69.txt) |
| `thiserror-impl` | `2.0.21` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/thiserror) | [text](rust-crates/thiserror-impl-2.0.21.txt) |
| `thread_local` | `1.1.10` | `MIT OR Apache-2.0` | [link](https://github.com/Amanieu/thread_local-rs) | [text](rust-crates/thread_local-1.1.10.txt) |
| `time` | `0.3.55` | `MIT OR Apache-2.0` | [link](https://github.com/time-rs/time) | [text](rust-crates/time-0.3.55.txt) |
| `time-core` | `0.1.9` | `MIT OR Apache-2.0` | [link](https://github.com/time-rs/time) | [text](rust-crates/time-core-0.1.9.txt) |
| `time-macros` | `0.2.32` | `MIT OR Apache-2.0` | [link](https://github.com/time-rs/time) | [text](rust-crates/time-macros-0.2.32.txt) |
| `tinystr` | `0.8.5` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/tinystr-0.8.5.txt) |
| `tinyvec` | `1.13.3` | `Zlib OR Apache-2.0 OR MIT` | [link](https://github.com/Lokathor/tinyvec) | [text](rust-crates/tinyvec-1.13.3.txt) |
| `tokio` | `1.53.1` | `MIT` | [link](https://github.com/tokio-rs/tokio) | [text](rust-crates/tokio-1.53.1.txt) |
| `tokio` | `1.54.2` | `MIT` | [link](https://github.com/tokio-rs/tokio) | [text](rust-crates/tokio-1.54.2.txt) |
| `tokio-macros` | `2.7.2` | `MIT` | [link](https://github.com/tokio-rs/tokio) | [text](rust-crates/tokio-macros-2.7.2.txt) |
| `tokio-rustls` | `0.26.4` | `MIT OR Apache-2.0` | [link](https://github.com/rustls/tokio-rustls) | [text](rust-crates/tokio-rustls-0.26.4.txt) |
| `tokio-stream` | `0.1.19` | `MIT` | [link](https://github.com/tokio-rs/tokio) | [text](rust-crates/tokio-stream-0.1.19.txt) |
| `tokio-util` | `0.7.19` | `MIT` | [link](https://github.com/tokio-rs/tokio) | [text](rust-crates/tokio-util-0.7.19.txt) |
| `tokio-util` | `0.7.20` | `MIT` | [link](https://github.com/tokio-rs/tokio) | [text](rust-crates/tokio-util-0.7.20.txt) |
| `toml` | `0.8.2` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml-0.8.2.txt) |
| `toml` | `1.1.6+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml-1.1.6+spec-1.1.0.txt) |
| `toml` | `1.2.3+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml-1.2.3+spec-1.1.0.txt) |
| `toml_datetime` | `0.6.3` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_datetime-0.6.3.txt) |
| `toml_datetime` | `1.1.1+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_datetime-1.1.1+spec-1.1.0.txt) |
| `toml_datetime` | `1.1.3+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_datetime-1.1.3+spec-1.1.0.txt) |
| `toml_edit` | `0.19.15` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_edit-0.19.15.txt) |
| `toml_edit` | `0.20.2` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_edit-0.20.2.txt) |
| `toml_edit` | `0.25.15+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_edit-0.25.15+spec-1.1.0.txt) |
| `toml_edit` | `0.25.21+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_edit-0.25.21+spec-1.1.0.txt) |
| `toml_parser` | `1.1.3+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_parser-1.1.3+spec-1.1.0.txt) |
| `toml_parser` | `1.1.7+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_parser-1.1.7+spec-1.1.0.txt) |
| `toml_writer` | `1.1.2+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_writer-1.1.2+spec-1.1.0.txt) |
| `toml_writer` | `1.2.0+spec-1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/toml-rs/toml) | [text](rust-crates/toml_writer-1.2.0+spec-1.1.0.txt) |
| `tower` | `0.5.3` | `MIT` | [link](https://github.com/tower-rs/tower) | [text](rust-crates/tower-0.5.3.txt) |
| `tower-http` | `0.6.11` | `MIT` | [link](https://github.com/tower-rs/tower-http) | [text](rust-crates/tower-http-0.6.11.txt) |
| `tower-layer` | `0.3.3` | `MIT` | [link](https://github.com/tower-rs/tower) | [text](rust-crates/tower-layer-0.3.3.txt) |
| `tower-service` | `0.3.3` | `MIT` | [link](https://github.com/tower-rs/tower) | [text](rust-crates/tower-service-0.3.3.txt) |
| `tracing` | `0.1.44` | `MIT` | [link](https://github.com/tokio-rs/tracing) | [text](rust-crates/tracing-0.1.44.txt) |
| `tracing-attributes` | `0.1.31` | `MIT` | [link](https://github.com/tokio-rs/tracing) | [text](rust-crates/tracing-attributes-0.1.31.txt) |
| `tracing-attributes` | `0.1.32` | `MIT` | [link](https://github.com/tokio-rs/tracing) | [text](rust-crates/tracing-attributes-0.1.32.txt) |
| `tracing-core` | `0.1.36` | `MIT` | [link](https://github.com/tokio-rs/tracing) | [text](rust-crates/tracing-core-0.1.36.txt) |
| `tracing-core` | `0.1.37` | `MIT` | [link](https://github.com/tokio-rs/tracing) | [text](rust-crates/tracing-core-0.1.37.txt) |
| `tracing-log` | `0.2.0` | `MIT` | [link](https://github.com/tokio-rs/tracing) | [text](rust-crates/tracing-log-0.2.0.txt) |
| `tracing-subscriber` | `0.3.23` | `MIT` | [link](https://github.com/tokio-rs/tracing) | [text](rust-crates/tracing-subscriber-0.3.23.txt) |
| `tray-icon` | `0.25.1` | `MIT OR Apache-2.0` | [link](https://github.com/tauri-apps/tray-icon) | [text](rust-crates/tray-icon-0.25.1.txt) |
| `try-lock` | `0.2.5` | `MIT` | [link](https://github.com/seanmonstar/try-lock) | [text](rust-crates/try-lock-0.2.5.txt) |
| `typeid` | `1.0.3` | `MIT OR Apache-2.0` | [link](https://github.com/dtolnay/typeid) | [text](rust-crates/typeid-1.0.3.txt) |
| `typenum` | `1.20.1` | `MIT OR Apache-2.0` | [link](https://github.com/paholg/typenum) | [text](rust-crates/typenum-1.20.1.txt) |
| `uds_windows` | `1.2.1` | `MIT` | [link](https://github.com/haraldh/rust_uds_windows) | [text](rust-crates/uds_windows-1.2.1.txt) |
| `unicode-ident` | `1.0.26` | `(MIT OR Apache-2.0) AND Unicode-3.0` | [link](https://github.com/dtolnay/unicode-ident) | [text](rust-crates/unicode-ident-1.0.26.txt) |
| `unicode-ident` | `1.0.27` | `(MIT OR Apache-2.0) AND Unicode-3.0` | [link](https://github.com/dtolnay/unicode-ident) | [text](rust-crates/unicode-ident-1.0.27.txt) |
| `unicode-segmentation` | `1.14.0` | `MIT OR Apache-2.0` | [link](https://github.com/unicode-rs/unicode-segmentation) | [text](rust-crates/unicode-segmentation-1.14.0.txt) |
| `untrusted` | `0.9.0` | `ISC` | [link](https://github.com/briansmith/untrusted) | [text](rust-crates/untrusted-0.9.0.txt) |
| `url` | `2.5.9` | `MIT OR Apache-2.0` | [link](https://github.com/servo/rust-url) | [text](rust-crates/url-2.5.9.txt) |
| `urlpattern` | `0.6.0` | `MIT` | [link](https://github.com/denoland/rust-urlpattern) | [text](rust-crates/urlpattern-0.6.0.txt) |
| `utf8_iter` | `1.1.0` | `Apache-2.0 OR MIT` | [link](https://github.com/hsivonen/utf8_iter) | [text](rust-crates/utf8_iter-1.1.0.txt) |
| `utf_types` | `1.0.0` | `Apache-2.0 OR MIT` | [link](https://github.com/hsivonen/utf_types) | [text](rust-crates/utf_types-1.0.0.txt) |
| `uuid` | `1.26.1` | `Apache-2.0 OR MIT` | [link](https://github.com/uuid-rs/uuid) | [text](rust-crates/uuid-1.26.1.txt) |
| `uuid` | `1.29.3` | `Apache-2.0 OR MIT` | [link](https://github.com/uuid-rs/uuid) | [text](rust-crates/uuid-1.29.3.txt) |
| `valuable` | `0.1.1` | `MIT` | [link](https://github.com/tokio-rs/valuable) | [text](rust-crates/valuable-0.1.1.txt) |
| `version-compare` | `0.2.1` | `MIT` | [link](https://gitlab.com/timvisee/version-compare) | [text](rust-crates/version-compare-0.2.1.txt) |
| `version_check` | `0.9.5` | `MIT/Apache-2.0` | [link](https://github.com/SergioBenitez/version_check) | [text](rust-crates/version_check-0.9.5.txt) |
| `vswhom` | `0.1.0` | `MIT` | [link](https://github.com/nabijaczleweli/vswhom.rs) | [text](rust-crates/vswhom-0.1.0.txt) |
| `vswhom-sys` | `0.1.3` | `MIT` | [link](https://github.com/nabijaczleweli/vswhom-sys.rs) | [text](rust-crates/vswhom-sys-0.1.3.txt) |
| `walkdir` | `2.5.1` | `Unlicense/MIT` | [link](https://github.com/BurntSushi/walkdir) | [text](rust-crates/walkdir-2.5.1.txt) |
| `want` | `0.3.2` | `MIT` | [link](https://github.com/seanmonstar/want) | [text](rust-crates/want-0.3.2.txt) |
| `wasi` | `0.11.1+wasi-snapshot-preview1` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | [link](https://github.com/bytecodealliance/wasi) | [text](rust-crates/wasi-0.11.1+wasi-snapshot-preview1.txt) |
| `wasip2` | `1.0.4+wasi-0.2.12` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | [link](https://github.com/bytecodealliance/wasi-rs) | [text](rust-crates/wasip2-1.0.4+wasi-0.2.12.txt) |
| `wasm-bindgen` | `0.2.129` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen) | [text](rust-crates/wasm-bindgen-0.2.129.txt) |
| `wasm-bindgen` | `0.2.130` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen) | [text](rust-crates/wasm-bindgen-0.2.130.txt) |
| `wasm-bindgen-futures` | `0.4.80` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/futures) | [text](rust-crates/wasm-bindgen-futures-0.4.80.txt) |
| `wasm-bindgen-macro` | `0.2.129` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro) | [text](rust-crates/wasm-bindgen-macro-0.2.129.txt) |
| `wasm-bindgen-macro` | `0.2.130` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro) | [text](rust-crates/wasm-bindgen-macro-0.2.130.txt) |
| `wasm-bindgen-macro-support` | `0.2.129` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support) | [text](rust-crates/wasm-bindgen-macro-support-0.2.129.txt) |
| `wasm-bindgen-macro-support` | `0.2.130` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support) | [text](rust-crates/wasm-bindgen-macro-support-0.2.130.txt) |
| `wasm-bindgen-shared` | `0.2.129` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared) | [text](rust-crates/wasm-bindgen-shared-0.2.129.txt) |
| `wasm-bindgen-shared` | `0.2.130` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared) | [text](rust-crates/wasm-bindgen-shared-0.2.130.txt) |
| `wasm-streams` | `0.5.0` | `MIT OR Apache-2.0` | [link](https://github.com/MattiasBuelens/wasm-streams/) | [text](rust-crates/wasm-streams-0.5.0.txt) |
| `web-sys` | `0.3.107` | `MIT OR Apache-2.0` | [link](https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/web-sys) | [text](rust-crates/web-sys-0.3.107.txt) |
| `web-time` | `1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/daxpedda/web-time) | [text](rust-crates/web-time-1.1.0.txt) |
| `web_atoms` | `0.2.6` | `MIT OR Apache-2.0` | [link](https://github.com/servo/html5ever) | [text](rust-crates/web_atoms-0.2.6.txt) |
| `web_atoms` | `0.3.0` | `MIT OR Apache-2.0` | [link](https://github.com/servo/html5ever) | [text](rust-crates/web_atoms-0.3.0.txt) |
| `webkit2gtk` | `2.0.2` | `MIT` | [link](https://github.com/tauri-apps/webkit2gtk-rs) | [text](rust-crates/webkit2gtk-2.0.2.txt) |
| `webkit2gtk-sys` | `2.0.2` | `MIT` | [link](https://github.com/tauri-apps/webkit2gtk-rs) | [text](rust-crates/webkit2gtk-sys-2.0.2.txt) |
| `webpki-root-certs` | `1.0.12` | `CDLA-Permissive-2.0` | [link](https://github.com/rustls/webpki-roots) | [text](rust-crates/webpki-root-certs-1.0.12.txt) |
| `webview2-com` | `0.39.1` | `MIT` | [link](https://github.com/wravery/webview2-rs) | [text](rust-crates/webview2-com-0.39.1.txt) |
| `webview2-com-macros` | `0.8.1` | `MIT` | [link](https://github.com/wravery/webview2-rs) | [text](rust-crates/webview2-com-macros-0.8.1.txt) |
| `webview2-com-sys` | `0.39.1` | `MIT` | [link](https://github.com/wravery/webview2-rs) | [text](rust-crates/webview2-com-sys-0.39.1.txt) |
| `winapi` | `0.3.9` | `MIT/Apache-2.0` | [link](https://github.com/retep998/winapi-rs) | [text](rust-crates/winapi-0.3.9.txt) |
| `winapi-i686-pc-windows-gnu` | `0.4.0` | `MIT/Apache-2.0` | [link](https://github.com/retep998/winapi-rs) | [text](rust-crates/winapi-i686-pc-windows-gnu-0.4.0.txt) |
| `winapi-util` | `0.1.11` | `Unlicense OR MIT` | [link](https://github.com/BurntSushi/winapi-util) | [text](rust-crates/winapi-util-0.1.11.txt) |
| `winapi-x86_64-pc-windows-gnu` | `0.4.0` | `MIT/Apache-2.0` | [link](https://github.com/retep998/winapi-rs) | [text](rust-crates/winapi-x86_64-pc-windows-gnu-0.4.0.txt) |
| `window-vibrancy` | `0.8.1` | `Apache-2.0 OR MIT` | [link](https://github.com/tauri-apps/tauri-plugin-vibrancy) | [text](rust-crates/window-vibrancy-0.8.1.txt) |
| `windows` | `0.62.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-0.62.2.txt) |
| `windows-collections` | `0.3.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-collections-0.3.2.txt) |
| `windows-core` | `0.62.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-core-0.62.2.txt) |
| `windows-future` | `0.3.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-future-0.3.2.txt) |
| `windows-implement` | `0.60.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-implement-0.60.2.txt) |
| `windows-interface` | `0.59.3` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-interface-0.59.3.txt) |
| `windows-link` | `0.101.0` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-link-0.101.0.txt) |
| `windows-link` | `0.2.1` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-link-0.2.1.txt) |
| `windows-native-keyring-store` | `1.1.0` | `MIT OR Apache-2.0` | [link](https://github.com/open-source-cooperative/windows-native-keyring-store.git) | [text](rust-crates/windows-native-keyring-store-1.1.0.txt) |
| `windows-numerics` | `0.3.1` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-numerics-0.3.1.txt) |
| `windows-registry` | `0.101.0` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-registry-0.101.0.txt) |
| `windows-result` | `0.101.0` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-result-0.101.0.txt) |
| `windows-result` | `0.4.1` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-result-0.4.1.txt) |
| `windows-strings` | `0.101.0` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-strings-0.101.0.txt) |
| `windows-strings` | `0.5.1` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-strings-0.5.1.txt) |
| `windows-sys` | `0.101.0` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-sys-0.101.0.txt) |
| `windows-sys` | `0.45.0` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-sys-0.45.0.txt) |
| `windows-sys` | `0.52.0` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-sys-0.52.0.txt) |
| `windows-sys` | `0.59.0` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-sys-0.59.0.txt) |
| `windows-sys` | `0.61.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-sys-0.61.2.txt) |
| `windows-targets` | `0.42.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-targets-0.42.2.txt) |
| `windows-targets` | `0.52.6` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-targets-0.52.6.txt) |
| `windows-threading` | `0.2.1` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-threading-0.2.1.txt) |
| `windows-version` | `0.1.7` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows-version-0.1.7.txt) |
| `windows_aarch64_gnullvm` | `0.42.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_aarch64_gnullvm-0.42.2.txt) |
| `windows_aarch64_gnullvm` | `0.52.6` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_aarch64_gnullvm-0.52.6.txt) |
| `windows_aarch64_msvc` | `0.42.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_aarch64_msvc-0.42.2.txt) |
| `windows_aarch64_msvc` | `0.52.6` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_aarch64_msvc-0.52.6.txt) |
| `windows_i686_gnu` | `0.42.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_i686_gnu-0.42.2.txt) |
| `windows_i686_gnu` | `0.52.6` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_i686_gnu-0.52.6.txt) |
| `windows_i686_gnullvm` | `0.52.6` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_i686_gnullvm-0.52.6.txt) |
| `windows_i686_msvc` | `0.42.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_i686_msvc-0.42.2.txt) |
| `windows_i686_msvc` | `0.52.6` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_i686_msvc-0.52.6.txt) |
| `windows_x86_64_gnu` | `0.42.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_x86_64_gnu-0.42.2.txt) |
| `windows_x86_64_gnu` | `0.52.6` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_x86_64_gnu-0.52.6.txt) |
| `windows_x86_64_gnullvm` | `0.42.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_x86_64_gnullvm-0.42.2.txt) |
| `windows_x86_64_gnullvm` | `0.52.6` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_x86_64_gnullvm-0.52.6.txt) |
| `windows_x86_64_msvc` | `0.42.2` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_x86_64_msvc-0.42.2.txt) |
| `windows_x86_64_msvc` | `0.52.6` | `MIT OR Apache-2.0` | [link](https://github.com/microsoft/windows-rs) | [text](rust-crates/windows_x86_64_msvc-0.52.6.txt) |
| `winnow` | `0.5.40` | `MIT` | [link](https://github.com/winnow-rs/winnow) | [text](rust-crates/winnow-0.5.40.txt) |
| `winnow` | `1.0.4` | `MIT` | [link](https://github.com/winnow-rs/winnow) | [text](rust-crates/winnow-1.0.4.txt) |
| `winnow` | `1.0.5` | `MIT` | [link](https://github.com/winnow-rs/winnow) | [text](rust-crates/winnow-1.0.5.txt) |
| `winreg` | `0.56.0` | `MIT` | [link](https://github.com/gentoo90/winreg-rs) | [text](rust-crates/winreg-0.56.0.txt) |
| `wit-bindgen` | `0.57.1` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | [link](https://github.com/bytecodealliance/wit-bindgen) | [text](rust-crates/wit-bindgen-0.57.1.txt) |
| `writeable` | `0.6.4` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/writeable-0.6.4.txt) |
| `wry` | `0.57.4` | `Apache-2.0 OR MIT` | [link](https://github.com/tauri-apps/wry) | [text](rust-crates/wry-0.57.4.txt) |
| `x11` | `2.21.0` | `MIT` | [link](https://github.com/AltF02/x11-rs.git) | [text](rust-crates/x11-2.21.0.txt) |
| `x11-dl` | `2.21.0` | `MIT` | [link](https://github.com/AltF02/x11-rs.git) | [text](rust-crates/x11-dl-2.21.0.txt) |
| `x11rb` | `0.13.2` | `MIT OR Apache-2.0` | [link](https://github.com/psychon/x11rb) | [text](rust-crates/x11rb-0.13.2.txt) |
| `x11rb-protocol` | `0.13.2` | `MIT OR Apache-2.0` | [link](https://github.com/psychon/x11rb) | [text](rust-crates/x11rb-protocol-0.13.2.txt) |
| `xkeysym` | `0.2.1` | `MIT OR Apache-2.0 OR Zlib` | [link](https://github.com/notgull/xkeysym) | [text](rust-crates/xkeysym-0.2.1.txt) |
| `yoke` | `0.8.4` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/yoke-0.8.4.txt) |
| `yoke-derive` | `0.8.4` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/yoke-derive-0.8.4.txt) |
| `zbus` | `5.19.0` | `MIT` | [link](https://github.com/z-galaxy/zbus/) | [text](rust-crates/zbus-5.19.0.txt) |
| `zbus-lockstep` | `0.5.2` | `MIT` | [link](https://github.com/luukvanderduim/zbus-lockstep) | [text](rust-crates/zbus-lockstep-0.5.2.txt) |
| `zbus-lockstep-macros` | `0.5.2` | `MIT` | [link](https://github.com/luukvanderduim/zbus-lockstep) | [text](rust-crates/zbus-lockstep-macros-0.5.2.txt) |
| `zbus-secret-service-keyring-store` | `1.0.1` | `MIT OR Apache-2.0` | [link](https://github.com/open-source-cooperative/zbus-secret-service-keyring-store.git) | [text](rust-crates/zbus-secret-service-keyring-store-1.0.1.txt) |
| `zbus_macros` | `5.19.0` | `MIT` | [link](https://github.com/z-galaxy/zbus/) | [text](rust-crates/zbus_macros-5.19.0.txt) |
| `zbus_names` | `4.3.5` | `MIT` | [link](https://github.com/z-galaxy/zbus/) | [text](rust-crates/zbus_names-4.3.5.txt) |
| `zbus_xml` | `5.2.1` | `MIT` | [link](https://github.com/z-galaxy/zbus/) | [text](rust-crates/zbus_xml-5.2.1.txt) |
| `zcheapstr` | `1.1.0` | `MIT` | [link](https://github.com/z-galaxy/zcheapstr/) | [text](rust-crates/zcheapstr-1.1.0.txt) |
| `zcheapstr` | `1.4.0` | `MIT` | [link](https://github.com/z-galaxy/zcheapstr/) | [text](rust-crates/zcheapstr-1.4.0.txt) |
| `zerofrom` | `0.1.8` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/zerofrom-0.1.8.txt) |
| `zerofrom-derive` | `0.1.8` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/zerofrom-derive-0.1.8.txt) |
| `zeroize` | `1.9.1` | `Apache-2.0 OR MIT` | [link](https://github.com/RustCrypto/utils) | [text](rust-crates/zeroize-1.9.1.txt) |
| `zerotrie` | `0.2.5` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/zerotrie-0.2.5.txt) |
| `zerovec` | `0.11.9` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/zerovec-0.11.9.txt) |
| `zerovec-derive` | `0.11.7` | `Unicode-3.0` | [link](https://github.com/unicode-org/icu4x) | [text](rust-crates/zerovec-derive-0.11.7.txt) |
| `zlib-rs` | `0.6.9` | `Zlib` | [link](https://github.com/trifectatechfoundation/zlib-rs) | [text](rust-crates/zlib-rs-0.6.9.txt) |
| `zmij` | `1.0.23` | `MIT` | [link](https://github.com/dtolnay/zmij) | [text](rust-crates/zmij-1.0.23.txt) |
| `zvariant` | `5.15.1` | `MIT` | [link](https://github.com/z-galaxy/zbus/) | [text](rust-crates/zvariant-5.15.1.txt) |
| `zvariant_derive` | `5.15.1` | `MIT` | [link](https://github.com/z-galaxy/zbus/) | [text](rust-crates/zvariant_derive-5.15.1.txt) |
| `zvariant_utils` | `4.2.0` | `MIT` | [link](https://github.com/z-galaxy/zbus/) | [text](rust-crates/zvariant_utils-4.2.0.txt) |
