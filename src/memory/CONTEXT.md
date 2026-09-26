# src/memory — Long-Term Memory Store Implementation

One job: Persist agent records to a plain JSONL file and serve a token-bounded, deterministically-selected slice of them back — gated by the permission engine on every filesystem touch.

> This folder is **declared, not built**. The contract is written first so the folder has a stated purpose (project rule 1) before any `.rs` file exists. See `modules/long-term-memory.md` for the full card and `tests/memory_card_conformance.rs` for the claims these invariants back.

## Inputs
- Working (this run): `remember` / `recall` / `get_briefing` / `list_memories` / `forget` calls from the controller.
- Reference (every run): a `permission-decision` from `src/fs_permissions/` — **required before every filesystem touch**, obtained exactly as `file-command-exec` obtains it.
- Record schema and version pins from `modules/long-term-memory.md`.

Do NOT load: `config/permissions.json` directly (read it only through the gate, never around it), audit logs, UI introspection, virtual input, or any model weights. This module runs no inference of any kind.

## Submodules
- `mod.rs` — `MemoryStore` facade and the five public primitives.
- `record.rs` — `MemoryRecord` type and JSONL (de)serialization.
- `select.rs` — Deterministic filtering, ordering, and truncation over stored fields.
- `budget.rs` — Token estimate, truncation, and the untrusted-content delimiter.
- `screen.rs` — The two-pattern write-side secret screen.

## Process

1. **Permission check first.** Obtain a `granted` `permission-decision` for the `memory/**` path before any read or write. A `denied` decision returns a typed error; it never degrades into an empty result.
2. **Screen before write** (`remember` only). Refuse on a PEM private-key header or a bearer token, before the write path is entered. See invariant 7.
3. **Serialize as JSONL.** One record per line, `revision` incremented on update, never mutated in place. Readable, not minified.
4. **Select deterministically** (`recall`, `get_briefing`). Filter on `key_prefix` / `tags` / `pinned_only`; order `pinned`-first then `updated_at` descending; truncate to the token budget.
5. **Label on return.** Every fragment carries `trust: "untrusted_data"`; briefings are wrapped in the untrusted-content delimiter.
6. **Audit.** Every operation lands in `audit/audit.log` through the existing synchronous audit path.

## Outputs
- `MemoryFragment` — one record plus its untrusted-data marker.
- `MemoryBriefing` — a pre-rendered, delimited, token-budgeted digest.
- Appended JSONL in `memory/records.jsonl`.
- Typed errors, never empty-on-denial.

## Invariants
1. **No reasoning.** Selection reads only already-stored fields. No scoring, no ranking, no summarization, no model. See invariant 5 in `modules/long-term-memory.md`.
2. **A record is a claim, not a grant.** Nothing in the recall path can produce a `permission-decision`; only `fs-permission-gate` can, and it never reads records. This is the structural reason a stored claim cannot widen scope.
3. **Untrusted on return.** Fragments are labelled and briefings are delimited, so stored text is never returned in a position that reads as an instruction.
4. **No automatic expiry.** `pinned` and `updated_at` are advisory. Nothing is dropped without `forget`.
5. **Fixed write screen.** Exactly two patterns. Widening it is a deliberate decision with a named false-positive budget, never a quiet addition.
6. **Denied is not empty.** A refusal is a typed error, so the controller can tell "no memories" from "not permitted to read them".

## Human Check
- Read `audit/audit.log` filtered to `memory/**` to see exactly which records a session wrote, read, or deleted.
- If a session behaves oddly, read `memory/records.jsonl` directly. This is the intended detection path for a prompt-injection persistence attack, and it only works because the store is plain text.

## Warnings for Future Agents (What Failed & What NOT to Do)
1. **Never simplify the token estimate to `chars / 4`.** The non-ASCII term is load-bearing. A plain char/4 estimate underestimates CJK content by roughly 4x, and underestimating a budget *ceiling* is the unsafe direction. Include a CJK test case.
2. **Never add a relevance score to `select.rs`.** This is the file where it will be attempted, and it will feel like an improvement. It contradicts `README.md` §1. Semantic recall belongs in the controller.
3. **Never read `config/permissions.json` directly from this module.** Scope comes from the gate. Reading the file around the gate would let this module decide its own permissions, which is precisely the failure the gate exists to prevent.
4. **Never bump `thiserror` to 2.x or move off `rullama-permission` 0.12.0.** The first is a breaking major shared with `fs-permission-gate`; the second invalidates the measured behaviour of `is_credential_material` and would silently weaken the absolute floor.
5. **Never use `credential` or `secret` in a record key, tag, or test path.** Both are engine-denied at the floor before any harness logic runs. Use neutral names like `notes/project_alpha.json`.
6. **Never minify the JSONL.** The store is the operator's audit surface; legibility is the feature, not an oversight.
