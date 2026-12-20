# `crates/backend-linux` — The AT-SPI2 Backend

The **code** for the [`backend-linux`](../../modules/ui-introspection/backend-linux.md) module: a
Linux AT-SPI2 client that walks the accessibility bus and dumps what it finds as
JSON.

| | |
|---|---|
| Blueprint (the spec) | [`modules/ui-introspection/backend-linux.md`](../../modules/ui-introspection/backend-linux.md) |
| Module status | [`_index/MODULES.md`](../../_index/MODULES.md) |
| Binary | `atspi-tree` |
| Depends on | `atspi`, `tokio`, `serde`, `serde_json` |
| Depended on by | **nothing yet** — see [Not yet the backend](#not-yet-the-backend) |

> **Factory vs. product.** The module card is the *specification* and is stable
> across runs. This folder is the *product*: the code that exists today. They
> disagree in places, and both disagreements are listed below rather than hidden.

---

## What it does today

```
main.rs        CLI: --app NAME, --output FILE, --help. Walks, serializes, writes.
connection.rs  Opens the accessibility bus. Explains the three ways it can fail.
tree.rs        UiNode / ApplicationTree, and the depth-first walk that fills them.
```

One run: connect to the AT-SPI bus → enumerate registered applications from the
registry root → recurse into each application's accessible tree → print or write
the whole thing as JSON.

It reads only. There is no code path here that mutates anything on screen — see
[D1](../../docs/adr/) for why that is structural, not a convention.

---

## How to test this code independently

This crate is standalone on purpose: it depends on **nothing** in this workspace,
so it builds and runs without the core, the server, or the CLI.

```sh
# 1. Build it alone
cargo build -p backend-linux

# 2. Automated tests for this crate alone
cargo test  -p backend-linux

# 3. The argument parser, with no desktop and no AT-SPI bus at all
cargo run -p backend-linux -- --help
cargo run -p backend-linux -- --unknown-flag   # exits 2
```

`cargo test` currently runs **zero tests** — there are none written yet. That is
stated here rather than implied by an empty `tests/`, so nobody reads a green run
as coverage.

### What each check can and cannot tell you

| Check | Needs a desktop? | What it proves |
|---|---|---|
| `cargo build` | no | The crate compiles against the pinned engine stack. |
| `--help`, bad flag | no | Argument parsing and exit codes. |
| Full walk → JSON | **yes** | Traversal, AT-SPI property reads, serialization. |
| Anything in CI | no | **Nothing yet.** See below. |

### The manual smoke test

Requires a Linux session with AT-SPI2 running (`at-spi2-core` installed) and at
least one app exposing accessibility data.

```sh
cargo run -p backend-linux -- --output /tmp/tree.json
python3 -m json.tool /tmp/tree.json | head -40
```

Three outcomes, and each means something different:

1. **Non-empty JSON with `bus_name` / `object_path` / `role` / `children`** — the
   walk worked.
2. **`ERROR: AT-SPI accessibility is disabled for this session`** — the desktop
   has accessibility off. On GNOME:
   `gsettings set org.gnome.desktop.interface toolkit-accessibility true`, then
   **restart the apps** — they do not re-register after the setting changes.
3. **A near-empty tree with no error at all** — the classic silent failure. Apps
   that do not register with AT-SPI, or an app that exposes nothing, produce this
   rather than an error. Diagnose the desktop, not this code.

Scope it down with `--app firefox` (substring match on the accessible root name,
case-insensitive) when a full dump is too much to read.

### Why there is no CI coverage, and what would fix it

The subject of this crate is a live desktop bus. Asserting against a real
AT-SPI2 session produces a test that fails on CI, on a developer laptop with a
different toolkit, and on any machine without a session bus — which is to say,
everywhere CI runs.

The answer already exists in this project and is not optional: the
`fixture-backend` feature in
[`crates/ui-introspection`](../ui-introspection/CONTEXT.md) builds synthetic trees
headlessly ([D10](../../docs/adr/)). When this crate's traversal moves
behind the core's `UiBackend` trait, the walk logic becomes testable against that
fixture with no display. Until then, the honest status is: manual verification
only.

---

## Not yet the backend

This crate is **not** the `UiBackend` implementation its module card describes. It
is the spike that proved AT-SPI2 can be driven directly. Concretely:

| Module card promises | Reality |
|---|---|
| Implements `UiBackend` | No impl exists — the trait has no code yet. |
| Produces core `NodeRef` / `RawNode` | It defines its **own** `UiNode` in `tree.rs`. Two node types will have to converge. |
| `zbus` + `tokio` for concurrent extraction | Sequential D-Bus calls, one node at a time. `tokio` is present but only for the runtime. |
| Cache-first via `Cache.GetItems` | Not implemented. Every node is read live. |
| Stale-object handling → `IntrospectionError::ElementStale` | Every property read is `.ok()`-swallowed into `Option`/empty. See below. |
| Bounded walk (`TreeBudget`) | **Unbounded**, and cycle-guarded only by a visited-set. |
| Role normalization, pruning, addressing | Not here. Belong to stages 3–7 in the core. |

**The swallowed-error problem is the important row.** `tree.rs` discards every
AT-SPI failure with `.ok()` and `unwrap_or_default()`. That is acceptable for a
dump tool and **unacceptable** for the crate that implements
[D7](../../docs/adr/) ("a typed error is never an empty result") — a
node whose properties failed to read is currently indistinguishable from a node
with no properties. Fix it when the `UiBackend` impl is written, not before.

---

## Dependencies and licensing

Audited **2026-10-02**. This crate's subtree is **86 external crates**; the
workspace [`Cargo.lock`](../../Cargo.lock) holds 120 registry packages in total,
and **all 120 were queried at their exact versions**. Full census and evidence:
[`docs/development/dependencies.md`](../../docs/development/dependencies.md).

| Crate | Version | Licence | Verdict |
|---|---|---|---|
| `atspi` | `0.30.0` | Apache-2.0 OR MIT | clear — vendored licence files confirmed |
| `tokio` | `1.53.1` | MIT | clear |
| `serde` | `1.0.229` | MIT OR Apache-2.0 | clear |
| `serde_json` | `1.0.151` | MIT OR Apache-2.0 | clear |

118 of the 120 are MIT or Apache-2.0 in some spelling. The remainder are still
permissive; two are worth naming: `r-efi` offers LGPL-2.1-or-later as an
alternative — take MIT or Apache and no LGPL obligation arises — and
`unicode-ident` adds Unicode-3.0, which is permissive but not on the preferred
list in `_shared/project-constraints.md`.

`atspi`'s MSRV is 1.77.2; the highest MSRV anywhere in the lock is 1.85
(`indexmap`, `toml_parser`, `uds_windows`, `uuid`). Both under this workspace's
1.88 floor.

---

## Open items

Manifest cleanup, deliberately **not** done in the move that created this folder.
Each is a one-line change with a buildable verification.

1. **Inherit versions from the workspace**, as the other three crates do:
   `version.workspace`, `edition.workspace`, `rust-version.workspace`, and
   `serde` / `serde_json` as `{ workspace = true }`.
2. **Pin `atspi` with `=`.** It is 0.x; [D12](../../docs/adr/) requires
   exact pins. Note precisely what the caret currently allows: `version = "0.30"`
   means `>=0.30.0, <0.31.0`, so it cannot cross a breaking minor bump — it can
   still float to any `0.30.x` patch, whose licence must be re-read before taking
   it (D12 exists because "latest" on a fast-moving 0.x crate is an accident).
3. **Add `[lints] workspace = true`.** Untested here — `unwrap_used`, `expect_used`
   and `panic` are warnings and `tree.rs` contains an `unreachable!` and an
   `expect`. Check the build output before assuming it is clean.
4. **Decide `default-features` for `atspi`.** It is currently `true`. D12's
   `default-features = false` argument was about a library consumer rejecting a
   CLI binary; that argument is weaker for a crate that *is* the consumer.
   Record the answer either way.
5. **Declare `rust-version`.** The workspace floor is 1.88; nothing in the tree
   needs more than 1.87.

---

## See also

| | |
|---|---|
| Module card | [`modules/ui-introspection/backend-linux.md`](../../modules/ui-introspection/backend-linux.md) |
| Prototype usage notes | [`README.md`](README.md) |
| Dependency audit | [`docs/development/dependencies.md`](../../docs/development/dependencies.md) |
| Decisions | [`docs/adr/`](../../docs/adr/) |
| Engine gate (unresolved) | [`docs/agent-docs/investigations/engine-gate.md`](../../docs/agent-docs/investigations/engine-gate.md) |
| Core crate contract | [`crates/ui-introspection/CONTEXT.md`](../ui-introspection/CONTEXT.md) |