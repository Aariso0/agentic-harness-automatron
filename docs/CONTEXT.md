# `docs/` — Specifications

Every contract this project implements, stated where it can be read, tested
against, and — where possible — generated from the source.

Nothing here describes the *implementation*; that is
[`crates/`](../crates/). These files describe **what must be true**.

---

## Contents

| File | What it specifies | Generated? |
|---|---|---|
| [`requirements.md`](requirements.md) | R1–R18: perception pipeline; R19–R28: host, agent, and safety contracts | No — hand-written, authoritative |
| [`schema.md`](schema.md) | `UITreeNode` wire schema, plus the v2 candidate/action/consent/media shapes | **No — hand-maintained until `gen-schema` exists**; R14 catches drift |
| [`protocol.md`](protocol.md) | Daemon envelope, methods, error codes, MCP mapping; Part II is the v2 gateway, consent, media, and control messages | **No — hand-written**; the types in `crates/harness-ipc` and `src/ipc/protocol.rs` are authoritative |
| [`testing.md`](testing.md) | How to prove each layer works: Rust tests, socket client, MCP handshake, model wiring | No — hand-written procedure, verified on each run |
| [`engine-gate.md`](engine-gate.md) | The blocking engine decision, and where its answer goes | No |
| [`decisions.md`](decisions.md) | Design decisions in full, including rejections | No |
| [`dependencies.md`](dependencies.md) | Dependency and licence policy, audit table | No |

---

## Why these two rot

`schema.md` and `protocol.md` are the two documents most likely to **rot into
lying**. They describe a wire format, and the source types are the actual
definition. A hand-maintained copy of a serialized struct is a document that is
wrong within two releases and nobody notices until a client breaks.

Neither is generated today: the `gen-schema` binary described by `schema.md`
does not exist yet, and the protocol envelope is split between
`crates/harness-ipc` (payloads) and `src/ipc/protocol.rs` (envelope). Until the
generators land, the conformance tests are the drift check — R14 for the schema,
and the daemon/MCP end-to-end test for the protocol.

When you change a wire type, update the document by hand **and** add or update
the test that pins it. When you change the *intent*, change the type first, then
the document.

---

## Authority

**`requirements.md` wins.**

Where these documents disagree, the requirements are authoritative. The README is
the design; the requirements are the contract. If you find a conflict, flag it
rather than silently picking one — a conflict between two specs is a defect in the
specs.

---

## Rules for adding a document

1. **One subject per file.** A file covering three things is three files that
   nobody reads.
2. **State it so it can be checked.** If a reader cannot tell whether it is true,
   it is not a specification.
3. **Say what would change it.** A specification with no stated boundary is a
   rule.
4. **No duplicated truth.** If a fact lives in two documents, one of them is
   going to be stale. Link instead.

---

## The open questions

Not everything here is settled. These are unresolved and tracked in the
[README's open questions](../README.md#open-questions):

| # | Question | Which documents are provisional because of it |
|---|---|---|
| 1 | Which extraction engine? | `schema.md` §6 (`NodeId` shape), `dependencies.md` §4 |
| 2 | Latency budget per call | — (affects the README's performance table) |
| 3 | Hidden vs collapsed elements | `schema.md` §5 (`v` field semantics) |
| 4 | Change subscriptions | `protocol.md` (no subscription method yet) |
| 5 | Untrusted-content marking | `schema.md` §7 (the `u` field is a proposal) |
| 6 | Chromium / Electron coverage | `requirements.md` R3.4 assumes it holds |
| — | Distribution model | ✅ Resolved: `dependencies.md` §2 — source-available, commercial under SACL 1.0 (2026-12-09) |
| — | Sensitive values in snapshots | `decisions.md` D14 — **open**, not yet a requirement |