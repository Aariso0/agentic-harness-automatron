# `docs/` — Project Documentation

This directory is the documentation layer for the project. It holds the
contracts the code implements, the decisions behind them, the stack actually in
use, and the verified state of the work.

Nothing here describes implementation mechanics that the source already states
better. These files describe **what must be true**, **why it is that way**, and
**how to check it**.

---

## Authority

The authority order is:

1. **Implementation** — the source tree is the authority for current behaviour.
2. **Manifests and lockfiles** — dependencies and versions.
3. **Tests** — verified expected behaviour.
4. **Contracts** — [`requirements.md`](requirements.md) is the product contract
   and wins over design prose.
5. **Human documentation** — architecture, development, API, feature, and
   operations documents.
6. **Agent documentation** — detailed internal knowledge in
   [`agent-docs/`](agent-docs/INDEX.md).
7. **Decision records** — historical reasoning in [`adr/`](adr/README.md).

Where documents disagree, that conflict is a defect in the documentation and
must be reported rather than silently resolved. A document that claims behaviour
the code does not implement is wrong until the code or the document is corrected
deliberately.

---

## Human documentation

### Top-level references

| Document | What it contains |
|---|---|
| [`README.md`](README.md) | This index, authority order, and documentation rules |
| [`requirements.md`](requirements.md) | R1–R18: perception pipeline; R19–R28: host, agent, and safety contracts |
| [`status.md`](status.md) | Current verified state, open work, open questions, and known side effects |

### Architecture — `architecture/`

| Document | What it contains |
|---|---|
| [`technology-stack.md`](architecture/technology-stack.md) | Languages, runtimes, frameworks, libraries, and tools actually in use, with their sources |

The canonical stack and version list lives only in
[`technology-stack.md`](architecture/technology-stack.md). Other documents link
to it instead of restating versions.

### API and wire contracts — `api/`

| Document | What it contains |
|---|---|
| [`protocol.md`](api/protocol.md) | Daemon envelope, methods, error codes, MCP mapping; Part II is the v2 gateway, consent, media, and control messages |
| [`schema.md`](api/schema.md) | `UITreeNode` wire schema, plus the v2 candidate/action/consent/media shapes |

### Features — `features/`

| Document | What it contains |
|---|---|
| [`desktop-ui.md`](features/desktop-ui.md) | Desktop UI module: states, endpoints, spawn, consent, tray, keyboard, files, and tests |

### Development — `development/`

| Document | What it contains |
|---|---|
| [`testing.md`](development/testing.md) | How to prove each layer works: Rust tests, socket client, desktop UI, MCP handshake, model wiring |
| [`dependencies.md`](development/dependencies.md) | Dependency and licence policy, audit history, and recorded exceptions |

### Operations — `operations/`

| Document | What it contains |
|---|---|
| [`release.md`](operations/release.md) | Version source, release workflow, and the artifact set |

### Decisions — `adr/`

| Document | What it contains |
|---|---|
| [`README.md`](adr/README.md) | Index of numbered Architecture Decision Records |

Each accepted decision is a historical record. Do not rewrite an accepted
decision when the system changes; add a new record and mark the old one
superseded.

---

## Agent documentation

Detailed internal knowledge for coding agents lives in
[`agent-docs/`](agent-docs/INDEX.md), with every file indexed in
[`agent-docs/INDEX.md`](agent-docs/INDEX.md).

| Document | What it contains |
|---|---|
| [`INDEX.md`](agent-docs/INDEX.md) | Master index of every agent documentation file, its scope, keywords, and when to consult it |
| [`architecture/system-internals.md`](agent-docs/architecture/system-internals.md) | Repository internals, process boundaries, crate map, and execution paths |
| [`reference/code-map.md`](agent-docs/reference/code-map.md) | What each source file is used for, replacing explanatory code comments |
| [`investigations/engine-gate.md`](agent-docs/investigations/engine-gate.md) | The blocking engine decision and the evidence behind it |
| [`investigations/history.md`](agent-docs/investigations/history.md) | Chronological record of durable project events |

Agent documentation is consulted through the index before implementing or
debugging. Keep the index current whenever an agent document is added, moved,
renamed, or removed.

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
   not who changed them. Chronology belongs in
   [`history.md`](agent-docs/investigations/history.md).
6. **No inline comments in code.** Explanations belong here, and the file map
   in [`code-map.md`](agent-docs/reference/code-map.md) says what each source
   file is for.
7. **Index every agent document.** Add an entry to
   [`agent-docs/INDEX.md`](agent-docs/INDEX.md) when creating an agent document
   and remove it when deleting one.

---

## Why the wire documents rot

[`schema.md`](api/schema.md) and [`protocol.md`](api/protocol.md) are the two
documents most likely to drift into lies. They describe a wire format, and the
source types are the actual definition. A hand-maintained copy of a serialized
struct is wrong within two releases and nobody notices until a client breaks.

Neither is generated today: the `gen-schema` binary described by [`schema.md`](api/schema.md)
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
