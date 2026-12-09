---
module: long-term-memory
status: drafted
consumes: [permission-decision]
produces: [memory-fragment, memory-briefing]
last-updated: 2026-09-27 (license audit: all 6 items Allowed, MIT elected across the board; redo content preserved)
---

# What it does
Persists agent knowledge across sessions as plain, operator-readable records and serves a token-bounded slice of them back. It stores and serves; it never interprets, scores, or ranks.

# In Use
- [serde](https://serde.rs/) / [serde_json](https://docs.rs/serde_json/) - Record serialization. Already a workspace dependency via `fs-permission-gate`; JSONL puts the store in the same shape as `audit/audit.log`, so the operator reads both the same way.
- [rullama-permission](https://docs.rs/crate/rullama-permission/latest) - The permission engine. Memory calls are ordinary file operations and route through the same gate as `read_file`/`write_file`. Reusing the existing engine is what makes "a record cannot grant scope" structurally true rather than aspirational.
- [chrono](https://docs.rs/chrono/) - ISO-8601 timestamps on every record, matching the audit trail's format.
- [tokio](https://tokio.rs/) - Non-blocking I/O, consistent with the rest of the harness.
- [thiserror](https://docs.rs/thiserror/) - Typed errors, consistent with the rest of the harness.

### License audit
Checked 2026-09-27 against the crates.io registry API and the vendored `.crate` tarballs, not against memory. Project model: **source-available, commercial under SACL 1.0** (see `_shared/project-constraints.md` § Licensing).

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| serde 1.0 | `MIT OR Apache-2.0` | Allowed | Dual-licensed; elect MIT to avoid the NOTICE-carry-forward duty. | None |
| serde_json 1.0 | `MIT OR Apache-2.0` | Allowed | Dual-licensed; elect MIT to avoid the NOTICE-carry-forward duty. | None |
| rullama-permission 0.12.0 | `MIT OR Apache-2.0` | Allowed | Dual-licensed. Both `LICENSE-MIT` and `LICENSE-APACHE` ship in the tarball, so the project may elect MIT and drop every Apache notice duty. | None |
| chrono 0.4.x | `MIT OR Apache-2.0` | Allowed | Dual-licensed; elect MIT to avoid the NOTICE-carry-forward duty. | None |
| tokio 1.36+ | `MIT` | Allowed | MIT only, no Apache duties attached. | None |
| thiserror 1.0.x | `MIT OR Apache-2.0` | Allowed | Dual-licensed; elect MIT to avoid the NOTICE-carry-forward duty. | None |

> Every dependency here is clear for a source-available commercial product. The dual-licensed ones are clear *only because the MIT option is elected* — see the election note in `_shared/project-constraints.md` § Licensing.

# Excluded
Research-ruled-out. Grouped where the reason is genuinely shared.

**Vector / semantic search — rejected: requires a model inside the harness.**
- [hnsw_rs](https://crates.io/crates/hnsw_rs) (0.3.4) - ANN search needs embeddings, which means running inference in the harness process. This is the exact "logic in harness" violation `_shared/project-constraints.md` forbids. Semantic retrieval is a controller concern.

**Full search engines — rejected: out of proportion to a few hundred records.**
- [tantivy](https://crates.io/crates/tantivy) (0.26.2) - A complete inverted-index search engine, with an index an operator cannot meaningfully read.
- [rusqlite](https://crates.io/crates/rusqlite) (0.40.2) - Close call. Genuinely capable, but adds a C dependency and write amplification for a store that is read whole, and its FTS tokenizer would disagree with the model's own tokenizer about what fits in the window.

**Binary embedded stores — rejected: a store the operator cannot read is a store whose contents must be taken on trust.**
- [redb](https://crates.io/crates/redb) (4.3.0) - The strongest alternative considered, and pure-Rust ACID. Lost on one point that matters more than durability here: a binary file cannot be opened and skimmed by an operator auditing a suspected poisoned note, which is the entire basis of the injection-containment argument in `README.md` §8.
- [fjall](https://crates.io/crates/fjall) (3.1.10) - LSM store; binary, same objection.
- [jammdb](https://crates.io/crates/jammdb) (0.11.0) - LMDB bindings; requires a C toolchain, and LMDB's single-writer lock model is wrong for a harness that may have several sessions open.
- [sled](https://crates.io/crates/sled) (0.34.7) - Deprecated by its own author in favour of redb/fjall; binary, same objection.
- [memmap2](https://crates.io/crates/memmap2) (0.9.11) - Tempting for a hot-path read, but mmap semantics sit badly against the synchronous-write durability pattern this project requires, and at a few hundred records the read is not the bottleneck.

**Binary serialization — rejected: same readability requirement as above.**
- [postcard](https://crates.io/crates/postcard) (1.1.3) - Compact and fast, but a record would no longer be greppable or skimmable.
- [rmp-serde](https://crates.io/crates/rmp-serde) (1.3.1) - MessagePack; same objection.
- [bincode](https://crates.io/crates/bincode) (3.0.0) - Same objection.

**Tokenizers — rejected: a BPE table silently becomes wrong when the model changes.**
- [tiktoken-rs](https://crates.io/crates/tiktoken-rs) (0.12.1) - Bundles a large BPE table and hard-couples the budget to one model's tokenizer. The controller may switch models between versions; the budget must not quietly stop being true. Replaced by a documented estimate (see Exact stack).
- [tokenizers](https://crates.io/crates/tokenizers) (0.23.2; 1.0.0-rc.2 prerelease) - HuggingFace-scale dependency for what is a linear scan.

**Small utilities — rejected: each would be a new dependency for something the standard library already does adequately.**
- [unicode-width](https://crates.io/crates/unicode-width) (0.2.2) - Close call, and the research that rejected it changed the design. It reports *display* width, which is a proxy for token count rather than a measurement of it. The hand-rolled non-ASCII rule in Exact stack is both simpler and strictly more conservative for the scripts where a char/4 estimate fails worst.
- [regex](https://crates.io/crates/regex) (1.13.1) - The write screen is two fixed substring checks; a regex engine is a large dependency for a substring test.
- [fst](https://crates.io/crates/fst) (0.4.7) - Immutable finite-state transducers, excellent for static dictionaries, but the store needs in-place revision updates.
- [lru](https://crates.io/crates/lru) (0.18.5) - An in-memory cache in front of the store would create a second, RAM-resident copy of untrusted recalled content. That widens the injection surface rather than narrowing it.

# Exact Stack
Versions are the **workspace-resolved** pins from `Cargo.lock`, not the newest published release. A memory module that cannot compile against the workspace it ships in is not a decision, it is a wish.

| Concern | Choice | Version | Why |
|---|---|---|---|
| Language | Rust | 1.80+ (edition 2021) | Matches `fs-permission-gate` and `session-lifecycle`; zero-overhead handoff on the hot path. |
| Record Format | serde + serde_json, JSON Lines | 1.0.229 / 1.0.151 | Already resolved in the lockfile. One `MemoryRecord` per line, human-readable by design. |
| Access Control | rullama-permission | 0.12.0 | Memory is filesystem-gated, so the existing policy engine is the correct and only authority. **Do not bump** — the absolute floor's behaviour was measured against 0.12.0 (see `modules/fs-permission-gate.md`), so a version change invalidates `is_credential_material`. |
| Token Budget | Hand-rolled estimate, no crate | n/a (internal, `budget.rs`) | `estimated_tokens = (ascii_chars / 4) + non_ascii_chars`. The non-ASCII term is load-bearing, not decoration: `chars / 4` alone underestimates a Japanese or Chinese briefing by roughly 4x, and underestimating a budget *ceiling* is the one direction that is not safe. Counting every non-ASCII character as a full token is conservative for exactly the scripts where the naive estimate breaks. The budget bounds a window; it does not predict one, and is documented as an estimate rather than a measurement. |
| Timestamps | chrono | 0.4.45 | ISO-8601, consistent with the audit trail. |
| Runtime | tokio | 1.53.1 | Non-blocking, consistent with the rest of the harness. |
| Errors | thiserror | 1.0.69 | **Do not bump to 2.x.** The workspace pins `thiserror = "1.0"`; 2.0.21 is published, but it is a breaking major change shared with `fs-permission-gate`, and a memory store is not the place to force it. |
| Write Screen | `str::contains` substring checks | n/a (internal, `screen.rs`) | Two fixed patterns. See Security Invariants, invariant 3. |

**One new dependency: none.** Every crate above is already resolved in `Cargo.lock`. That is a deliberate outcome, not a coincidence — this module sits in the hot path, and the cheapest dependency is the one not added.

# File & Folder Layout
ICM separation: implementation under `src/` (Code role), runtime state under `memory/` (Product role), contract declared in `CONTEXT.md` at each folder root per project rule 1.

```
src/memory/                          Code — the store's implementation
├─ CONTEXT.md                        folder contract: inputs, invariants, outputs, human check
├─ mod.rs                            MemoryStore facade; the five public primitives
├─ record.rs                         MemoryRecord type + JSONL (de)serialization
├─ select.rs                         deterministic filter/order/truncate — no scoring, no inference
├─ budget.rs                         token estimate + the untrusted-content delimiter
└─ screen.rs                         narrow write-side secret screen

memory/                              Product — the store's runtime artifacts
├─ CONTEXT.md                        folder contract: invariants + operator review checklist
└─ records.jsonl                     the records themselves (gitignored, like audit/*.log)

tests/
└─ memory_card_conformance.rs        asserts every numbered claim on this card
```

`src/memory/CONTEXT.md` is declared here and must exist before any `.rs` file is written — an undeclared folder breaks ICM rule 1 and leaves the next agent with no statement of what the folder is for.

# Setup Sequence
1. `mkdir -p src/memory` and write `src/memory/CONTEXT.md` first. The folder contract precedes the code.
2. Add `memory/**` to both `read_paths` and `write_paths` in `config/permissions.json`. **This must land before the module runs** — without it every `remember()` falls out of scope and triggers a consent prompt, defeating the semi-automatic model this module exists to serve.
3. Confirm `memory/records.jsonl` is in `.gitignore` alongside `audit/*.log`.
4. Define `MemoryRecord` in `record.rs` with `#[serde(rename_all = "snake_case")]`, fields `key`, `content`, `tags`, `pinned`, `created_at`, `updated_at`, `revision`. `revision` increments on every update and a record is never mutated in place, so a stale read is detectable.
5. Implement `select.rs` against stored fields only, then write the test asserting selection output depends solely on `key`, `tags`, `pinned`, and `updated_at`. That test is the mechanical guard on the no-reasoning boundary and is the single most important test on this card.
6. Implement the token estimate in `budget.rs` per the Exact stack formula, including the non-ASCII term, with a CJK test case.
7. Implement the store read/write in `mod.rs`, requiring a `permission-decision` before every filesystem touch, exactly as `file-command-exec` does.
8. Implement `screen.rs` and call it from `remember` *before* the write path is entered.
9. Write `tests/memory_card_conformance.rs` covering Security Invariants 1-7, modelled on the existing `tests/module_card_conformance.rs`.

No `cargo add` step: the dependency set is unchanged from the workspace.

# Why this shape
The module is deliberately inert in the same way `file-command-exec` is inert: it does not decide *whether* something should be remembered, only how to store and serve it. That is the requirement, not caution. `README.md` §1 and `_shared/project-constraints.md` both forbid the harness from reasoning, and a memory store is the most tempting place in the whole system to start — relevance ranking genuinely looks like a natural part of "memory". It is not. The controller knows what it just learned and what it needs next; the harness knows only what was written down and how to hand it back inside a budget.

The store is JSONL rather than a database for a connected reason: **it is the audit surface.** Every other candidate that won on engineering grounds — redb, fjall, rusqlite — lost on the single question of whether an operator can open the file and read it. A store that cannot be read is a store whose contents must be accepted on the harness's word, and the whole injection-containment argument in `README.md` §8 depends on the opposite being true. Durability is a solved problem here that a text file already solves; legibility under adversarial content is not.

The permission gate is reused rather than reimplemented, which is what converts "a record cannot grant scope" from a promise into a mechanism. A memory record naming `/etc/**` is inert not because the module promises to ignore it, but because nothing in the recall path can produce a `permission-decision` — the only thing that can do that is `fs-permission-gate`, and it has never heard of the record.

# Connections
- **Consumes:** `permission-decision` from `fs-permission-gate`. Every one of the five primitives requires a `granted` decision against `memory/**` before touching disk. A `denied` decision must surface as a typed error, never as an empty result — "you have no memories" and "you may not read them" are different facts and must not look alike to the controller.
- **Produces:** `memory-fragment` — one record plus its `trust: "untrusted_data"` marker, carrying `key`, `content`, `tags`, `pinned`, `updated_at`, `revision`. And `memory-briefing` — a pre-rendered digest wrapped in the untrusted-content delimiter. Shape is a fixed contract: changing either shape is a redo of this module that ripples into the controller's session-priming step.
- **Talks to via:** Function boundary only. The store is a plain file and no other module reads it directly; every access goes through the five primitives and therefore through the permission gate. The one exception is the operator, who reads `memory/records.jsonl` as a human during review — that is the point of keeping it plain text.

# Security Invariants
Each must be asserted by a named test in `tests/memory_card_conformance.rs`, following the pattern already proven in `modules/fs-permission-gate.md` and `tests/module_card_conformance.rs`. A code change that contradicts this table fails the build rather than rotting the docs.

| # | Invariant | Test |
|---|---|---|
| 1 | A record can never widen scope. Any path named in record content is re-checked by the gate at the moment of use, and the stored claim is discarded. | `row1_record_cannot_grant_scope` |
| 2 | Every recalled fragment carries `trust: "untrusted_data"`, and `get_briefing` wraps its output in the untrusted-content delimiter. | `row2_recall_is_labelled_untrusted` |
| 3 | A write carrying a PEM private-key header or a bearer token is refused, not stored. Fixed two-pattern set — no entropy scanning (see Open Questions). | `row3_write_screen_refuses_credential_material` |
| 4 | `forget` obeys the delete capability kill-switch; a disabled capability blocks it with no override, exactly as in `fs-permission-gate.md` row 2. | `row4_forget_obeys_capability_switch` |
| 5 | Selection depends only on stored fields (`key`, `tags`, `pinned`, `updated_at`) — no scoring, no inference, no model. | `row5_selection_is_field_deterministic` |
| 6 | Every memory operation is permission-checked and audited, and a denial is distinguishable from an empty result. | `row6_every_op_is_gated_and_audited` |
| 7 | The screen runs *before* the write path is entered, so refused content never lands on disk to be cleaned up. | `row7_screen_precedes_write` |
| 8 | Nothing auto-expires a record. `pinned` and `updated_at` are advisory; retention is `forget` and operator review only. | `row8_no_automatic_expiry` |

# Open Questions
None. All four questions carried by the first draft are now decided; the reasoning is recorded here so a future agent does not reopen them by accident.

1. **TTL / decay — decided: no automatic expiry.** Deciding a record has gone stale is a judgement, and judgement is reasoning, which this module may not perform. `pinned` and `updated_at` are advisory metadata only; nothing is ever dropped automatically. Enforced as invariant 8. The cost is accepted: the operator becomes the expiry mechanism, which is why `memory/CONTEXT.md` carries a periodic-review checklist.
2. **How wide the write screen — decided: exactly two fixed patterns, refuse on match, no entropy scanning.** A high-entropy scan has unbounded false positives on legitimate notes (hashes, base64 assets, opaque IDs) and a false *refusal* destroys data with no recovery path, whereas a false *pass* is caught by the operator review in `memory/CONTEXT.md`. Of the two failure modes, only one is recoverable, so take that one. Widening this is a deliberate future decision with a named false-positive budget, never a quiet addition.
3. **Store scope — decided: per-project, rooted at `<project-root>/memory/`.** Not an open choice at all: `_shared/project-constraints.md` already forbids modules from touching anything outside the project root, which forecloses a shared cross-project store. Recorded here so the reasoning is not re-litigated.
4. **Where relevance ranking legitimately lives — decided: nowhere in the harness, permanently.** If the controller needs semantic recall it is implemented in the controller, upstream of this module. This restates the module's core boundary rather than adding to it, and is why `select.rs` is called out by name in Build Notes.

# Build Notes for the Implementing Agent
- **The store has no context window.** Do not reason about "what fits in the harness" — the harness has none. The only budget that matters is the *controller's*, which is why `recall` and `get_briefing` take one.
- **Never let `select.rs` grow a relevance score.** Invariant 5 exists because this is the exact file where the attempt will be made, and the attempt will feel like an improvement. It converts a capability layer into a reasoning layer and contradicts `README.md` §1. If a future requirement genuinely needs semantic recall, it belongs upstream — do not satisfy it here.
- **Keep the non-ASCII term in the token estimate.** Dropping it to a plain `chars / 4` is a silent 4x budget overrun on CJK content, and the failure is invisible until a briefing overflows a real context window. See the Exact stack row.
- **Do not bump `thiserror` to 2.x or `rullama-permission` off 0.12.0.** Both are workspace-wide pins; the first is a breaking major shared with `fs-permission-gate`, and the second invalidates the measured behaviour of `is_credential_material`.
- **A denied recall is not an empty recall.** Returning `[]` on a permission denial tells the controller it has no memories when the truth is that it may not read them. Return a typed error.
- **Screen before write, not after.** Invariant 7: enter `screen.rs` first. A write-then-screen design leaves the secret on disk in the rejection path, which is the one outcome the screen exists to prevent.
- **Never use `credential` or `secret` in a record key, a tag, or a test fixture path.** Both are engine-denied at the absolute floor before any harness logic runs — the same trap as `modules/fs-permission-gate.md` Build Note 3. Use neutral names such as `notes/project_alpha.json`.
- **Do not relocate the store under `config/`.** `**/config/**` is in `high_risk_paths`, which would make every memory operation credential-gated and defeat the module. `memory/` is a top-level Product folder, sibling to `audit/`.
- **Keep the JSONL human-readable.** Compact minified serialization is correct for the UI tree (`README.md` §6) and wrong here. This is the one place in the harness where payload optimisation is deliberately declined, and Build Note-adjacent reasoning in Exact stack explains why.
