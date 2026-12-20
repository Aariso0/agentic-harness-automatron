# Dependencies and Licensing

**Distribution model: source-available, commercial** under the Automatron
Source-Available Commercial License (SACL) 1.0 (recorded 2026-10-19, licence
updated 2026-12-09 — see §2). Only permissive licences are acceptable, with
recorded exceptions; see §1.

---

## 1. Policy

### Audit, do not infer

Every dependency is licence-audited **before** adoption, and the audit is
**measured**:

1. Read the manifest `license` field **at the exact version being adopted**.
2. Read what the package actually vendors — licence text files in the published
   `.crate`, not the repository's `README`.
3. Record the exact version audited in the table below.
4. Record the actual `LICENSE` field, which is sometimes `"MIT OR Apache-2.0"`
   and sometimes just `"MIT"`. These are different obligations.

A crate's reputation is not evidence. Licences change between releases, and
transitive dependencies are where surprises live.

### Blockers: any non-permissive licence

Strong copyleft (GPL, AGPL, LGPL in a linking-sensitive position), source-available
licences whose terms conflict with SACL 1.0, non-commercial restrictions,
unlicensed code, and any dependency with no licence field at all.

**These are hard blockers.** The distribution model is recorded (§2):
source-available and commercial under SACL 1.0. A strong-copyleft obligation
cannot be honoured in a commercial distribution, so permissive licences (MIT,
Apache-2.0, BSD) remain the default answer — see
[`_shared/project-constraints.md`](../../_shared/project-constraints.md).

**Recorded exception: MPL-2.0.** `option-ext` 0.2.0 is MPL-2.0, a file-level
copyleft licence. It is compatible with a commercial distribution provided the
source of the MPL-covered files stays available; that source is the published
crate and this repository's `THIRD_PARTY_LICENSES/` folder. It is accepted as a
recorded exception, not a precedent for GPL, AGPL, or LGPL dependencies.

### Pin exactly

Every dependency is pinned with `=` for the same reason as the engine (D12):
0.x series make `^` unsafe, and "latest" on a fast-moving crate is a build-time
accident. For 1.x crates `^` is acceptable where a breaking bump is a deliberate,
visible act.

---

## 2. Distribution model — **recorded 2026-10-19, updated 2026-12-09**

| Question | Answer |
|---|---|
| Is this shipped as commercial software? | **Yes.** Commercialised under SACL 1.0, which permits non-commercial public use and reserves commercial use to the Licensor. |
| Is it open source? | **No.** It is source-available: the source may be viewed and used non-commercially, but the licence is not OSI-approved and does not permit commercial use. |
| Is it distributed at all, or built and run internally? | **Yes.** Source is distributed under SACL 1.0, and the built product is distributed commercially by the Licensor. |
| Who holds the original-work copyright? | Aaditya Soni, with the Authorized Team Members listed in `LICENSE` authorised to develop and contribute. |

Recorded by the project owner on 2026-10-19; the distribution model was changed
from closed-source proprietary to SACL 1.0 on 2026-12-09. This section is the
authoritative home for the distribution model.

**Consequence:** every dependency must be permissive (MIT/Apache-2.0/BSD or
equivalent) unless an exception is recorded above. Audit every package as if
the binary ships to customers. Third-party notices and license texts are
collected in [`THIRD_PARTY_LICENSES/`](../../THIRD_PARTY_LICENSES/README.md).

Recorded as a prerequisite for the engine gate: the candidate engine is MIT,
which is fine under this model — but "the licence looks right" is not an audit,
and the distinction matters more here than it looks.

---

## 3. Direct dependencies

| Crate | Version | Licence | Audit status | Notes |
|---|---|---|---|---|
| `serde` | `"1.0"` → resolves `1.0.229` | MIT **OR** Apache-2.0 | ☐ audit at pin time | The dual field is a genuine either/or, not "MIT". |
| `serde_json` | `"1.0"` → resolves `1.0.151` | MIT **OR** Apache-2.0 | ☐ audit at pin time | |
| `thiserror` | `"1.0"` → resolves `1.0.69` | MIT **OR** Apache-2.0 | ☐ audit at pin time | Held at `1.0.x` as a measured pin (D26). `rmcp` pulls `2.0.21` transitively; both majors coexist by design. |
| `atspi` | `"=0.30.0"` → resolves `0.30.0` | **Apache-2.0 OR MIT** | ✅ **audited 2026-10-02** | Exact pin, as policy requires for 0.x. See below. |
| `tokio` | `"1.36"` → resolves `1.53.1` | MIT | ✅ **audited 2026-10-02** | 1.x — caret is acceptable. MSRV 1.71. |
| `xa11y` | `=0.15.1` | MIT | ☐ **pending engine gate** | ⚠️ Not a dependency. The manifest pin applies only if the gate adopts it. `default-features = false`. |

**Pins that exist:** `rmcp =3.6.0`, `atspi =0.30.0`, and `xa11y =0.15.1` if the
engine gate adopts it. Other direct dependencies use a caret within their major
series, as §1 permits. Resolved versions are read from `Cargo.lock` and are
restated only in [`technology-stack.md`](../architecture/technology-stack.md).

### Full resolved tree — audited 2026-12-09

`cargo metadata` against the resolved [`Cargo.lock`](../../Cargo.lock) enumerates
197 packages: 15 workspace-internal path crates and 182 third-party registry
crates. Every third-party crate declares a licence. The per-crate notice files
and full license texts are in
[`THIRD_PARTY_LICENSES/`](../../THIRD_PARTY_LICENSES/README.md).

| Manifest licence field | Count |
|---|---|
| `MIT OR Apache-2.0` | 104 |
| `MIT` | 41 |
| `Apache-2.0 OR MIT` | 25 |
| `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | 3 |
| `Apache-2.0` | 2 |
| `MIT/Apache-2.0` | 2 |
| `Unlicense OR MIT` | 2 |
| `(MIT OR Apache-2.0) AND Unicode-3.0` | 1 |
| `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | 1 |

No crate in the resolved tree is GPL, AGPL, SSPL, BUSL, ELv2, or
non-commercial. Two entries need a recorded decision rather than a clean pass:

- **`option-ext` 0.2.0 is MPL-2.0.** Accepted as the exception recorded in §1.
- **`r-efi` 6.0.0 is `MIT OR Apache-2.0 OR LGPL-2.1-or-later`.** The project
  elects MIT; no LGPL obligation is taken.

The census includes target-gated packages (`winapi`, `redox_syscall`, `wasi`,
`wasm-bindgen`, `r-efi`) that do not compile on `x86_64-unknown-linux-gnu`.
They are audited anyway.

### Workspace-internal crates

These are `path` dependencies, not registry packages, so they carry **no licence
obligation** and need no audit row. Listed so the dependency graph is legible:

| Crate | Role | Depends on |
|---|---|---|
| `ui-introspection-error` | Shared typed-error vocabulary (`IntrospectionError`) | `thiserror` only — a leaf, no I/O |
| `ui-introspection` | The core | `serde`, `serde_json`, `thiserror`, `ui-introspection-error` |
| `backend-trait` | OS backend contract | `thiserror`, `ui-introspection-error` |

### `atspi` / `tokio` — audited 2026-10-02, tree enumerated

Both are direct dependencies of
[`crates/backend-linux`](../../crates/backend-linux/CONTEXT.md).

| Property | `atspi` | `tokio` |
|---|---|---|
| Resolved version | `0.30.0` (also the newest published) | `1.53.1` |
| Manifest `license` | `Apache-2.0 OR MIT` | `MIT` |
| Vendored licence files | `LICENSE-APACHE2.txt` + `LICENSE-MIT.txt` — both shipped | `LICENSE` (MIT) |
| MSRV | 1.77.2 | 1.71 |

The **entire resolved tree was enumerated, and all 120 registry packages in
[`Cargo.lock`](../../Cargo.lock) were queried at their exact versions**:

```sh
cargo tree -p backend-linux --edges normal,build
```

| Licence field | Count | Verdict |
|---|---|---|
| `MIT` / `Apache-2.0` / `MIT OR Apache-2.0` (either spelling) | 114 | clear |
| `BSD-2-Clause OR Apache-2.0 OR MIT` (`zerocopy`, `zerocopy-derive`) | 2 | clear — BSD-2 is on the preferred list |
| `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` (`rustix`, `linux-raw-sys`, `wasi`) | 3 | clear |
| `Unlicense OR MIT` (`memchr`) | 1 | clear |
| `MIT OR Apache-2.0` **OR LGPL-2.1-or-later** (`r-efi`) | 1 | **either/or** — take MIT or Apache; no LGPL obligation arises |
| `(MIT OR Apache-2.0) AND Unicode-3.0` (`unicode-ident`) | 1 | **permissive but off-list** — Unicode-3.0 is not in `_shared/project-constraints.md` |

**No package in the tree lacks a licence field. No copyleft, source-available, or
non-commercial licence is present.**

Two notes on what this census is and is not:

1. It covers **target-gated packages too** — `winapi`, `redox_syscall`, `wasi`,
   `wasm-bindgen`, `r-efi` are in the lock but are not compiled on
   `x86_64-unknown-linux-gnu`. They are audited anyway; a licence problem that
   only surfaces on Windows is still a licence problem.
2. Vendored licence files were opened for the direct dependencies and the
   AT-SPI / `zbus` stack (`atspi`, `atspi-common`, `atspi-connection`,
   `atspi-proxies`, `zbus`, `zvariant`, `zbus_names`). For the remaining ~100
   packages the **manifest field** was audited, not the vendored text. Close that
   gap before distribution — §2 now records *distributed* as the assumed posture,
   and §1 step 2 asks for both.

**Highest MSRV anywhere in the tree: 1.85** (`indexmap`, `toml_parser`,
`uds_windows`, `uuid`) — under this workspace's 1.88 floor.

**Version drift, recorded because it bit once already.** The prototype carried its
own lockfile pinning `zbus 5.19.0` and `zvariant 5.15.0`. Entering the workspace
re-resolved those to `5.12.0` and `5.8.0`. Both were re-audited at the versions
that actually resolve; licences matched. A caret on a 0.x crate is not merely
untidy — it lets an audit describe a tree nobody builds.

### The candidate engine's transitive tree

Not yet enumerated — it must be, before adoption. (Done for `atspi` above; still
open for `xa11y`.)

```
cargo tree -p ui-introspection --edges normal
```

Record the result here. A direct dependency audit that stops at the direct
dependency is not an audit.

---

## 4. Per-crate notes

### `atspi` — adopted, audited 2026-10-02

Pure-Rust AT-SPI2 protocol implementation over `zbus`, from
[`odilia-app/atspi`](https://github.com/odilia-app/atspi). **Audited 2026-10-02 at
`0.30.0`.** This is the direct dependency of the `backend-linux` crate.

| Property | Value |
|---|---|
| Licence | `Apache-2.0 OR MIT`, confirmed in the vendored files |
| Current version at audit | `0.30.0` — also the newest published |
| MSRV | 1.77.2 (this workspace's floor is 1.88) |
| Default features | enabled in the manifest; see open item 4 in the crate's `CONTEXT.md` |
| Transitive tree | 86 external crates in this crate's subtree; 120 registry packages in the workspace lock — clear on every one, see §3 |
| Publisher | not recorded — check before adopting further |

**Licence history, checked because a downgrade is a licence regression.** Versions
`0.25.0`, `0.27.0`, `0.28.0`, `0.29.0` and `0.30.0` are all `Apache-2.0 OR MIT`.
The Rust AT-SPI2 stack is widely assumed to be LGPL (the C `at-spi2-core` it
interoperates with is LGPL-2.1); **that assumption is wrong for this crate.** It
was still worth measuring — "widely assumed" is exactly the reasoning §1 forbids.

**Concentration note, same shape as `xa11y`'s:** a 0.x crate with a single
maintainer ecosystem. That is a reason to pin exactly and re-audit on every bump,
not a reason to reject it. The manifest now pins it exactly.

**Adoption conditions:**

1. Pin with `=0.30.0`. Done — `crates/backend-linux/Cargo.toml` carries `=0.30.0`.
2. Decide `default-features`. Done — enabled explicitly in the manifest.
3. Re-audit the licence at whatever version a bump lands on, tree included.
4. §2 (distribution model) is recorded: source-available and commercial under
   SACL 1.0 — no further licence-model blocker from this crate's side.
5. This crate is **not** a resolution of the engine gate — see
   [`engine-gate.md`](../agent-docs/investigations/engine-gate.md) and D16.

### `tokio` — adopted, audited 2026-10-02

MIT, single `LICENSE` file, MSRV 1.71. 1.x, so `^` is acceptable under §1. The
server's transport layer is expected to need it too — when it does, add it once
to `[workspace.dependencies]` rather than twice to two manifests.

### `xa11y` — the leading candidate

Evaluated **2026-09-30**. **Not yet adopted; gated.**

| Property | Value |
|---|---|
| Licence | MIT, consistent across every published version |
| Current version at evaluation | `0.15.1` |
| MSRV | `1.88` |
| Default features | `["cli"]` — ships a CLI binary |
| Notable features | `strict-roles`, among others |
| Publisher | Single publisher |
| Release cadence | ~28 versions in ~6 months |

**Adoption conditions, all required:**

1. `=0.15.1` exact pin — 0.x, so `^` is unsafe.
2. `default-features = false` — the `cli` feature is not wanted by a library
   consumer.
3. Licence re-audited **at the pinned version**, including the transitive tree.
4. Distribution model confirmed (§2): source-available, commercial under SACL 1.0. Satisfied
   2026-10-19.
5. The engine gate resolved. See [`engine-gate.md`](../agent-docs/investigations/engine-gate.md).

**Not a licence issue, but the same discipline applies:** a single publisher on a
0.x crate with that release cadence is a supply-chain concentration. That is a
reason to pin exactly and to re-audit on every bump, not a reason to reject it —
but it should be a stated, accepted risk rather than an unnoticed one.

---

## 5. Adding a dependency

1. Write the requirement first — what does it replace? If nothing, why not std?
2. Check whether the core crate's no-I/O rule (D9) permits it. Almost certainly
   not, if it touches the filesystem or the network.
3. `cargo add`, then read the resolved version in `Cargo.lock`.
4. Audit **that exact version**: manifest `license` field plus vendored licence
   files.
5. Record it in §3 with the version and the audit date.
6. If it is 0.x, pin with `=`.

**A dependency added without a row in §3 is a review finding.**