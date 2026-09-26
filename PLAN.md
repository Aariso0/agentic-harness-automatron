# Plan: add `long-term-memory` module to the harness

> **Status: superseded.** The design below was the planning input. The authoritative blueprint is now `modules/long-term-memory.md`, which has since been redone — it decides all four questions left open here, and adds the `src/memory/` folder contract. Where the two differ, the card wins. Kept for the reasoning and the rejected-alternative ledger.

**Date:** 2026-09-27
**Repo:** `/mnt/shareddata/projects/agentic harness`
**Goal:** Add a durable, token-bounded long-term memory store so the controller can carry knowledge across sessions despite a small context window.

> This is a planning artifact. It lives at the project root and is not part of the module blueprint set. The blueprint itself is `modules/long-term-memory.md` once written.

---

## 1. The design line

The harness **stores and serves**; the controller **decides**.

Selection inside the harness is deterministic filtering and ordering over *already-stored fields* — key prefix, tags, `pinned`, `updated_at` — plus truncation to a token budget. No embeddings, no relevance scoring, no auto-summarization, no auto-recall.

**Why this boundary is not negotiable:** `README.md:19` states the harness "does not make decisions, plan, or reason — it only exposes primitives and enforces the permission boundary", and `_shared/project-constraints.md:13` promotes that to a hard project rule ("No Logic in Harness"). A memory module that scores or summarizes is reasoning, and would put the harness in the reasoning path.

The controller picks the filter; the harness serves it. This keeps README §1 literally true.

---

## 2. Primitives

| Function | Signature | Notes |
|---|---|---|
| `remember` | `(key, content, {tags, pinned}) -> {status, revision}` | Upsert one record |
| `recall` | `({key_prefix?, tags?, pinned_only?, limit?, token_budget?}) -> MemoryFragment[]` | Every fragment carries `trust: "untrusted_data"` |
| `get_briefing` | `(token_budget?) -> str` | One pre-rendered digest for session priming — highest-value call for a small context window |
| `list_memories` | `() -> [{key, tags, pinned, updated_at}]` | Metadata only, no bodies, so listing stays cheap |
| `forget` | `(key) -> status` | Rides the existing `can_delete` capability switch |

---

## 3. "Hint, never authority" — how it actually holds

Long-term memory is a prompt-injection **persistence** vector: a note written now is re-injected into the context window days later. Three mechanisms contain it, all checkable:

1. **Memory cannot mint scope.** Every memory op is a filesystem op on `memory/**`, so it routes through `fs-permission-gate` and is audited. If a record claims `/etc/**` is pre-approved, the gate still decides from `config/permissions.json`. The record is a *claim*, never a *grant*.
2. **Recalled content is labelled, not positioned as instruction.** Fragments return with `trust: "untrusted_data"`; `get_briefing` wraps its digest in an explicit delimiter.
3. **`forget` inherits the `can_delete` kill-switch**, an existing absolute floor.

---

## 4. Files

### New
- `modules/long-term-memory.md` — module card, per `_templates/module-card.md`
- `memory/CONTEXT.md` — Product-role folder declaration, sibling to `audit/`

### `README.md` edits
- §1 — add capability bullet
- §3 — add memory store box to the architecture diagram
- §4 — new **§4.4 Long-Term Memory Interface**
- §5 — new clause 8 (memory is a hint, never an authority)
- §6 — token-bounded recall
- §7 — API reference table rows
- §8 — injection-persistence bullet
- §9 — open questions

**Do NOT touch §10.** It carries the "Note for any AI agents: DO NOT read past this point" instruction.

### ICM wiring
- `CONTEXT.md` — module table row
- `_index/MODULES.md` — add as `- [ ]` (unimplemented; `fs-permission-gate` is `[x]` only because it is built and tested)
- `_index/CONNECTIONS.md` — four edges
- `AGENTS.md` **and** `CLAUDE.md` — these are two separate byte-identical files, **not** a symlink. Both need the edit.
- `_shared/project-constraints.md` — new invariant
- `config/CONTEXT.md` — note the new path entries

### Non-doc changes (alter runtime behavior)
- **`config/permissions.json`** — `write_paths` has no `memory/**` today, so every `remember()` would hit the consent prompt and break semi-automatic mode. Add `memory/**` to `read_paths` and `write_paths`, mirroring the existing `audit/**` pattern. Follows the repo's Factory/Product split: `config/**` is deliberately not agent-writable; Product artifacts are.
- **`.gitignore`** — add `memory/records.jsonl` alongside `audit/*.log`, since it is runtime state.

---

## 5. Stack: zero new dependencies

`serde` / `serde_json` (JSONL, same shape as `audit.log`), `tokio`, `chrono`, `thiserror`, `rullama-permission` — all already pinned in `Cargo.toml`.

Token budgeting is a character-based estimate, deliberately **not** `tiktoken-rs` (large BPE table, ties the harness to one tokenizer, and this is a hot-path module).

Excluded, with versions verified against crates.io on 2026-09-27:

| Crate | Latest stable | Why excluded |
|---|---|---|
| `tiktoken-rs` | 0.12.1 | Bundles a large BPE table; couples the harness to one tokenizer. |
| `tokenizers` | 0.23.2 (1.0.0-rc.2 prerelease) | HuggingFace, heavy; same coupling problem. |
| `rusqlite` | 0.40.2 | Unnecessary at this scale; an FTS tokenizer would disagree with the model's tokenizer. |
| `tantivy` | 0.26.2 | Full search engine — enormous overkill for a few hundred records. |
| `hnsw_rs` | 0.3.4 | Vector search requires embeddings, i.e. running a model inside the harness. |

---

## 6. Known problem — do not paper over

`remember` can write a plaintext secret into `records.jsonl` and re-surface it forever. The credential floor in `allowlist.rs` (`is_credential_material`) is **path**-based, so it does not protect record *content*.

Mitigation to implement: a narrow, zero-false-positive screen on write — PEM `-----BEGIN … PRIVATE KEY-----` header, and the `authorization: bearer` pattern.

General secret detection stays an **Open Item**. Do not claim it is solved.

---

## 7. Definition of Done

Per `CONTEXT.md`, a module is `drafted` when its card provides:
1. An exact, named tech stack with versions.
2. A complete file and folder layout.
3. A concrete setup sequence.
4. A verified connection map (consumes/produces).
