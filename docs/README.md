# `docs/` — Project Documentation

This directory is the documentation layer for the project. It holds the
contracts the code implements, the decisions behind them, the stack actually in
use, and the verified state of the work.

Nothing here describes implementation mechanics that the source already states
better. These files describe **what must be true**, **why it is that way**, and
**how to check it**.

---

## Contents

| File | What it contains |
|---|---|
| [`README.md`](README.md) | This index and the documentation rules |
| [`stack.md`](stack.md) | Languages, runtimes, frameworks, libraries, and tools actually in use, with their sources |
| [`decisions/README.md`](decisions/README.md) | Index of numbered decision records |
| [`requirements.md`](requirements.md) | R1–R18: perception pipeline; R19–R28: host, agent, and safety contracts |
| [`schema.md`](schema.md) | `UITreeNode` wire schema, plus the v2 candidate/action/consent/media shapes |
| [`protocol.md`](protocol.md) | Daemon envelope, methods, error codes, MCP mapping; Part II is the v2 gateway, consent, media, and control messages |
| [`testing.md`](testing.md) | How to prove each layer works: Rust tests, socket client, desktop UI, MCP handshake, model wiring |
| [`ui.md`](ui.md) | Desktop UI module: states, endpoints, spawn, consent, tray, keyboard, files, and tests |
| [`release.md`](release.md) | Version source, release workflow, and the artifact set |
| [`engine-gate.md`](engine-gate.md) | The blocking engine decision and the evidence behind it |
| [`dependencies.md`](dependencies.md) | Dependency and licence policy, audit history, and recorded exceptions |
| [`history.md`](history.md) | Chronological record of durable project events |
| [`status.md`](status.md) | Current verified state and open work |
| [`code-map.md`](code-map.md) | What each source file is used for, replacing explanatory code comments |

The canonical stack and version list lives only in [`stack.md`](stack.md).
Other documents link to it instead of restating versions.

---

## Authority

**`requirements.md` wins.**

Where these documents disagree, the requirements are authoritative. The root
README is the design; the requirements are the contract. If two documents
conflict, that conflict is a defect in the documentation and must be reported
rather than silently resolved.

The source tree and its tests are the authority for current behaviour. A
document that claims behaviour the code does not implement is wrong until the
code or the document is corrected deliberately.

---

## Rules for adding a document

1. **One subject per file.** A file covering three things is three files that
   nobody reads.
2. **State it so it can be checked.** If a reader cannot tell whether a claim is
   true, it is not a specification.
3. **Say what would change it.** A specification with no stated boundary is a
   rule.
4. **No duplicated truth.** If a fact lives in two documents, one will go
   stale. Link instead.
5. **No authorship or change-log prose.** Documents state what is true and why,
   not who changed them.
6. **No inline comments in code.** Explanations belong here, and the file map
   in [`code-map.md`](code-map.md) says what each source file is for.

---

## Why the wire documents rot

[`schema.md`](schema.md) and [`protocol.md`](protocol.md) are the two documents
most likely to drift into lies. They describe a wire format, and the source
types are the actual definition. A hand-maintained copy of a serialized struct
is wrong within two releases and nobody notices until a client breaks.

Neither is generated today: the `gen-schema` binary described by `schema.md`
does not exist yet, and the protocol envelope is split between
`crates/harness-ipc` (payloads) and `src/ipc/protocol.rs` (envelope). Until the
generators land, the conformance tests are the drift check — R14 for the schema,
and the daemon/MCP end-to-end test for the protocol.

When a wire type changes, update the document by hand **and** add or update the
test that pins it. When the intent changes, change the type first, then the
document.

---

## Open questions

The current questions, the documents they make provisional, and the state of
the work are kept in [`status.md`](status.md). They are not repeated here.
