# Agentic Desktop Automation Harness — Technical Specification

**Document status:** Draft v0.1
**Subject:** Harness-level capability layer exposed to an autonomous/semi-autonomous AI agent
**Purpose of this document:** Define, in formal terms, the functional surface, permission model, and operating assumptions of the harness, so that it can be implemented and integrated efficiently with the surrounding agent architecture.

---

## 1. Purpose and Scope

The harness is the execution layer that sits between an AI agent (the "controller") and the host operating system. It exposes a constrained, well-defined set of capabilities that let the agent:

1. Execute filesystem and shell-level operations (read, write, run commands), under an explicit permission model.
2. Query the current state of the screen as a structured, hierarchical representation of UI elements (a "spanning tree").
3. Drive a virtual mouse and keyboard to interact with that UI.
4. Do all of the above as a persistent background process, but the process is required to show a minimum of an ui element when its working or currently operational
5. through the ui there should be explicit access to kill this process, there shoud also be an globaley set shortcut for terminating this process 
6. Persist knowledge across sessions in a durable, token-bounded long-term memory store, so the controller is not confined to what happens to fit inside a single context window.

The harness is not itself the agent. It does not make decisions, plan, or reason — it only exposes primitives and enforces the permission boundary. All intelligence lives upstream, in the controller. This holds for the long-term memory store in §4.4 as much as for anything else: the harness persists and serves records, and the controller decides what is worth remembering and what to ask for.

### 1.1 Non-Goals / Explicit Assumptions

To keep this specification focused and efficient, the following subsystems are treated as **opaque, pre-existing dependencies**. Their internal implementation is intentionally out of scope for this document:

- **UI spanning-tree extraction** — the mechanism that walks the OS accessibility layer / window tree and produces the structured element tree is assumed to already exist. This spec only defines the *interface* the agent calls and the *shape* of the data it receives.
- **Virtual mouse and keyboard driver** — the underlying input-injection mechanism (however it simulates HID events at the OS level) is assumed to already exist. This spec only defines the *interface* the agent calls.

Both are consumed by the harness as black-box services and re-exposed to the agent through the function groups below.

---

## 2. Design Principles

| Principle | Implication |
|---|---|
| **Least privilege by default** | The agent has no filesystem access outside an initially granted scope. Every expansion of scope is an explicit, auditable event. |
| **Semi-automatic operation** | Inside the granted scope, the agent acts autonomously with no per-action confirmation. Outside it, the harness pauses and requests consent. This is a two-tier trust model, not a fully manual or fully autonomous one. The user can still allow specially denied permissions when needed by setting up a key/password to allow access. |
| **Interface-first abstraction** | Complex subsystems (UI-tree extraction, input injection) are exposed as narrow, stable function contracts. Their internals may change without affecting the agent. |
| **Environment-agnostic background operation** | The harness must function only when the ui elements is on the screen. This is done as an fail safe to ensure no unrequired/unnessarey actions are taken by the agent. |
| **Efficiency as a first-class constraint** | Because the harness sits in the hot path of an agent's perception-action loop, every call must be optimized for low latency and minimal payload size. See Section 6. |
| **Stored state is data, never authority** | Anything the agent persists — most importantly long-term memory (§4.4) — is re-validated by the permission gate when it is acted upon. A record can inform the controller; it can never widen what the controller is allowed to do. |

---

## 3. Architecture Overview

The harness sits as a single mediating layer between the controller and the host OS. Every capability in Section 4 is exposed through this layer, and every filesystem-adjacent call passes through the permission gate in Section 5 before it reaches the OS.

```
┌────────────────────────────┐
│      Controller (Agent)    │   plans, reasons, decides
└──────────────┬─────────────┘
               │ function calls (§4, §7)
┌──────────────▼──────────────┐
│           Harness           │
│                             │
│  ┌────────────────────────┐ │
│  │ Permission & Consent   │ │  gates §4.1 only (see §5)
│  │ Layer                  │ │
│  └───────────┬────────────┘ │
│  ┌───────────▼────────────┐ │
│  │ Capability Groups      │ │
│  │  §4.1 File & Command   │ │
│  │  §4.2 UI Introspection │ │
│  │  §4.3 Virtual Input    │ │
│  │  §4.4 Long-Term Memory │ │
│  └───────────┬────────────┘ │
│  ┌───────────▼────────────┐ │
│  │ Session Lifecycle      │ │
│  │  start/stop/status (§7)│ │
│  │  status indicator +kill│ │
│  │  switch/shortcut (§1)  │ │
│  └────────────────────────┘ │
└──────────────┬──────────────┘
               │ OS-level calls
┌──────────────▼──────────────┐
│      Host OS / Subsystems   │
│  • Filesystem & process exec│
│  • Accessibility/UI-tree    │
│    extraction (opaque, §1.1)│
│  • HID input injection      │
│    (opaque, §1.1)           │
│  • Long-term store: memory/ │
└─────────────────────────────┘
```

**Layers, top to bottom:**

1. **Controller.** The AI agent itself. Owns all planning and decision-making; treats the harness purely as a set of callable primitives with no hidden side effects.
2. **Harness — Permission & Consent Layer.** Intercepts every `read_file`, `write_file`, `list_directory`, and `execute_command` call and checks it against the current allow-list (§5.1). Out-of-scope calls are routed to `request_access` (§5.2) rather than failing outright, and calls against high-risk or denied paths are routed to the Credential Gate (§5.3) instead. This layer does not sit in front of §4.2 or §4.3, since those carry no filesystem risk (§5.4). It *does* sit in front of §4.4, because the long-term memory store is itself backed by ordinary files and carries the same data-egress risk as §4.1.
3. **Harness — Capability Groups.** The four function groups defined in §4, exposed as stable, narrow contracts regardless of how their underlying dependencies (UI-tree extraction, input injection) are implemented (§1.1).
4. **Harness — Session Lifecycle.** Manages the background process itself: `start_session`, `stop_session`, and `get_session_status` (§7), plus the always-visible status UI element and the global kill shortcut required by §1(4–5). This is the only layer with a persistent runtime footprint; the capability groups above it are stateless per call.
5. **Host OS / Subsystems.** The opaque, pre-existing dependencies from §1.1 — the real filesystem/process layer, the accessibility-tree walker, and the HID-level input driver. The harness treats these as black boxes and only guarantees the shape of what it re-exposes upstream.

**Control flow:** a typical perception-action step is `get_ui_tree`/`find_element` (read state) → controller reasons → `click`/`type_text`/`key_combo` (act) → optional `find_element` checkpoint to confirm the action landed, per the batching/interrupt model in §6. File and command calls follow the same call-then-confirm pattern but pass through the consent layer first when out of scope. Memory runs alongside this loop rather than inside it: at session start the controller primes itself with a single `get_briefing` call instead of reading records one by one, and writes back through `remember` when it learns something worth keeping. Both directions are controller decisions; the harness only stores and serves.

---

## 4. Functional Capability Groups

### 4.1 File & Command Execution Interface

Provides the agent with basic filesystem and process-execution primitives.

- `read_file(path)` — reads a file's contents.
- `write_file(path, content, mode)` — creates, overwrites, or appends to a file.
- `list_directory(path)` — lists entries in a directory.
- `execute_command(command, args, cwd, timeout)` — runs a shell command/process and returns stdout, stderr, and exit code.

**Constraint:** none of these calls may target a path outside the agent's currently granted scope. A call against an out-of-scope path does not fail silently — it is redirected into the consent flow described in Section 5.

### 4.2 UI State Introspection Interface

Provides the agent with a structured, hierarchical snapshot of everything currently rendered on screen — the "spanning tree" of UI elements.

- `get_ui_tree(root_id?)` — returns a tree of nodes rooted at the desktop (or at an optional subtree root), where each node carries at minimum: role/type, accessible name or text, bounding box, interactive state (enabled, focused, checked, etc.), and child nodes.
- `find_element(query)` — a targeted lookup (by role, text, id, or region) that returns a single node or small set of nodes without materializing the entire tree.

This module is read-only and requires no filesystem permission. Its internal extraction mechanism is out of scope for this spec (Section 1.1); the harness only guarantees the shape and freshness of the returned data.

### 4.3 Virtual Input Control Interface

Provides the agent with control over a virtual mouse and keyboard, so it can act on what `4.2` reports.

- `move_mouse(x, y, duration_ms?)`
- `click(button, x?, y?, click_count?)`
- `scroll(dx, dy)`
- `key_press(key)` / `key_combo(keys[])`
- `type_text(text, interval_ms?)`

The harness treats the underlying input-injection mechanism as an existing dependency (Section 1.1) and is responsible only for exposing a clean, stable call contract and for sequencing/queuing calls sanely.

### 4.4 Long-Term Memory Interface

Provides the agent with a durable store that outlives the session, so that knowledge does not have to survive inside a single context window. The store is a plain append-structured file under `memory/`, not an opaque index, so an operator can read everything the agent has chosen to keep.

- `remember(key, content, {tags, pinned})` — creates or updates one durable record; returns status and revision.
- `recall({key_prefix?, tags?, pinned_only?, limit?, token_budget?})` — returns matching records ordered `pinned`-first then most-recently-updated, truncated to a token budget.
- `get_briefing(token_budget?)` — returns one pre-rendered digest sized to fit the controller's context window, for use at session start.
- `list_memories()` — returns record keys and metadata only, never record bodies, so that enumerating memory stays cheap.
- `forget(key)` — removes a record; subject to the same capability kill-switch as any other delete.

**Constraint — the harness stores, the controller decides.** The harness performs no relevance scoring, no summarization, and no inference of any kind. Selection is deterministic filtering over fields already present on each record (key prefix, tags, `pinned`, `updated_at`), plus truncation to an explicit token budget. Deciding *what* is worth remembering, and *which* filter suits the moment, belongs upstream in the controller, consistent with Section 1. This is also why the store's own size is a non-issue: it is never loaded into the harness's own context, because the harness has no context to load it into. Nothing is ever expired automatically for the same reason — judging a record stale would be a judgement, and nothing is dropped without an explicit `forget` or operator review.

**Constraint — a memory is a claim, not a grant.** Records are ordinary files, so every call here routes through the permission gate in Section 5 exactly as Section 4.1 does. A record asserting that some path or rule is pre-approved carries no authority: when the controller goes to act on it, the gate evaluates the real path against `config/permissions.json` and the claim is discarded. Recalled content is returned as untrusted data, never in a position that reads as an instruction.

---

## 5. Permission & Trust Model ("Semi-Automatic Mode")

The harness is neither fully manual (confirm-every-action) nor fully autonomous (unrestricted access). It operates under a **scoped-consent model** with two enforcement tiers:

1. **Granted scope.** At session start, the agent is given an explicit allow-list of paths (e.g., a project directory, a downloads folder). Inside this scope, `read_file`, `write_file`, `list_directory`, and `execute_command` all run without further confirmation — this is the "automatic" half of semi-automatic. Access to a child directory inside the parent can be denied explicitly by the user.
2. **Out-of-scope access — General Consent Gate (Tier 1).** Any operation targeting a path outside the current allow-list, and which matches neither the high-risk nor the denied list, triggers `request_access(path, reason)`, which surfaces a Yes/No consent prompt to the operator. Execution pauses until the request is granted or denied — this is the "semi" half.
3. **Restricted access — Credential Gate (Tier 2).** Paths matching a configured **high-risk prefix** (e.g. `/vault/*`, `config/secrets/*`) or a **denied path** are checked *before* the allow-list and bypass the General Consent Gate entirely. Instead of a Yes/No, the operator must present a valid credential (key/password) held by the secret manager. The credential is validated synchronously inside the gate before access is granted, ensuring non-repudiation.
4. **Scope is additive and revocable.** Granting access to a new folder extends the allow-list for the remainder of the session (or persists, depending on operator choice); it never implicitly grants access to sibling or parent directories. A credential grant is narrower still: it unlocks **only the exact path requested**, for the current session, and is never persisted to the saved allow-list.
5. **A credential can release an explicit deny.** A path the operator placed on the denied list is not permanently unreachable: presenting a valid credential unlocks it for the session. Every such release is logged as a distinct, attributable audit event. Two floors remain absolute and no credential can lift them — the **absolute floor** (the policy engine's built-in keyword blocks, plus a non-configurable credential-material check that covers `.env`, `*.key`, `*.pem`, `*.p12`, `id_rsa`, `.netrc` and any path containing `credential` or `secret`) and a globally disabled filesystem capability.
6. **UI introspection and virtual input are not gated by this model.** They carry no filesystem risk and are treated as always-available primitives, since observing the screen and moving a cursor are not, by themselves, data-access events.
7. **Commands Restrictions.** The agent is not allowed to use `sudo` or destructive commands like `rm -rf`, `rmdir`, etc...
8. **Long-term memory is gated, and is a hint rather than an authority.** Unlike §4.2 and §4.3, the memory interface (§4.4) *is* filesystem-backed and therefore sits behind this layer: `remember`, `recall`, `get_briefing`, `list_memories`, and `forget` are permission-checked and audited like any other file operation. Three rules follow, and together they are what make persistence safe to add to a system that is otherwise stateless between sessions:
   - **A record cannot grant scope.** Memory content is data, never a grant. If a stored record claims a path is pre-approved, the gate still evaluates that path against the allow-list at the moment the controller tries to use it, and the claim is ignored. Scope is derived from `config/permissions.json` and operator consent only, never from anything the agent wrote.
   - **Recalled content is untrusted on return.** Fragments are tagged as untrusted data and briefings are wrapped in an explicit delimiter, so stored text cannot be replayed into the context window in a position that reads as an instruction.
   - **Deletes and writes inherit the existing controls.** `forget` is subject to the same delete capability kill-switch as any other removal, and a `remember` write is refused outright if it carries unambiguous credential material.

This keeps the agent unblocked for the vast majority of its work while ensuring the operator remains the gatekeeper for any expansion of filesystem reach. The Credential Gate is what lets the operator pre-commit a single password to "specially denied" assets, instead of approving each access individually.

---

## 6. Efficiency Requirements

Because the harness sits inside the agent's perception-action loop, its performance directly bounds how fast the agent can operate. Given the architecture surrounding it, the harness must be designed with these constraints:

- **Minimize round trips.** Prefer `find_element` (targeted queries) over full `get_ui_tree` dumps wherever the agent only needs one element; reserve full-tree calls for genuine full-context refreshes.
- **Diff-friendly state.** Where possible, the UI introspection module should support returning only what changed since the last snapshot, rather than forcing a full re-serialization every call.
- **Compact serialization.** The UI tree and command outputs should be returned in a compact, low-overhead format (e.g., minified JSON with short keys) rather than verbose markup, since payload size directly affects the agent's processing cost.
- **Non-blocking I/O.** File, command, and input operations should be asynchronous/non-blocking at the harness level so the agent is never stalled on a single slow call when others could proceed.
- **Input batching.** Sequences of mouse/keyboard actions (e.g., a drag, a multi-key combo, a string of typed text) should be exposed as single calls rather than forcing the agent to issue one call per primitive event. However, to ensure responsiveness to unexpected UI changes (such as pop-ups or system alerts), the harness must support an interrupt mechanism or a "checkpoint" system where the agent can optionally verify the UI state between batch steps or the harness can signal an unexpected state change to halt the batch.
- **Bounded consent latency.** The out-of-scope access flow (Section 5) should not block unrelated, in-scope operations — only the specific call that triggered it.
- **Bounded recall.** The controller's context window is the scarce resource that the long-term memory store exists to work around, so it must not become the thing that fills it. Every memory read is budgeted: `recall` and `get_briefing` take an explicit token budget and truncate deterministically instead of returning an unbounded store, and `list_memories` returns metadata only so that enumerating memory never floods the window.

---

## 7. API Reference Summary

| Function | Signature | Description | Permission Gate |
|---|---|---|---|
| `read_file` | `(path) -> content` | Read a file's contents | In-scope only |
| `write_file` | `(path, content, mode) -> status` | Create/overwrite/append a file | In-scope only |
| `list_directory` | `(path) -> entries[]` | List a directory's contents | In-scope only |
| `execute_command` | `(cmd, args, cwd, timeout) -> {stdout, stderr, exit_code}` | Run a shell command/process | In-scope only |
| `request_access` | `(path, reason) -> granted: bool` | Ask the operator to extend scope | Triggers consent prompt (Tier 1) or credential challenge (Tier 2) |
| `get_ui_tree` | `(root_id?) -> UITreeNode` | Full/partial snapshot of on-screen UI elements | None |
| `find_element` | `(query) -> UITreeNode[]` | Targeted UI element lookup | None |
| `move_mouse` | `(x, y, duration_ms?) -> status` | Move the virtual cursor | None |
| `click` | `(button, x?, y?, click_count?) -> status` | Virtual mouse click | None |
| `scroll` | `(dx, dy) -> status` | Virtual scroll | None |
| `key_press` / `key_combo` | `(key) / (keys[]) -> status` | Virtual key press / combination | None |
| `type_text` | `(text, interval_ms?) -> status` | Type a string via virtual keyboard | None |
| `remember` | `(key, content, {tags, pinned}) -> {status, revision}` | Create/update a durable memory record | In-scope only (`memory/**`) |
| `recall` | `({key_prefix?, tags?, pinned_only?, limit?, token_budget?}) -> MemoryFragment[]` | Token-bounded read of matching records, returned as untrusted data | In-scope only (`memory/**`) |
| `get_briefing` | `(token_budget?) -> briefing` | Pre-rendered, token-budgeted digest for session priming | In-scope only (`memory/**`) |
| `list_memories` | `() -> {key, tags, pinned, updated_at}[]` | Enumerate record metadata (never bodies) | In-scope only (`memory/**`) |
| `forget` | `(key) -> status` | Delete a memory record | In-scope only + delete capability enabled |
| `start_session` / `stop_session` | `() -> status` | Start/stop the background harness process | None |
| `get_session_status` | `() -> {running, ui_attached, scope[]}` | Report current harness state | None |

---

## 8. Security Considerations

- All out-of-scope filesystem access must be logged and attributable — the audit trail is what makes semi-automatic mode trustworthy.
- Credential-gated access needs a stronger audit trail still. A release of an explicitly denied path must be recorded as its own outcome, distinct from an ordinary consent grant, so that "the agent read `/etc/hosts`" is always distinguishable from "an operator deliberately unlocked `/etc/hosts` this session".
- Credentials are compared in constant time and are never written to the audit log, the saved allow-list, or any persisted session state. Session credential grants live only in memory and are lost when the harness exits.
- A credential grant is exact-path. Unlocking one file must never implicitly unlock its siblings or its parent directory, or the Credential Gate becomes a single-password bypass of the whole allow-list.
- `execute_command` is the highest-risk primitive, since a command can itself perform arbitrary file I/O; it should inherit the same scope check applied to `write_file`, evaluated against its working directory and any file arguments the harness can statically detect.
- Virtual input and UI introspection, while unrestricted by the file-scope model, should still be confined to the intended target session/display so the agent cannot act "blind" against a session other than the one it was dispatched to.
- Long-term memory is a prompt-injection **persistence** vector, and a more dangerous one than injection within a single session: a note written today is replayed into the context window of a session weeks from now, where it carries no visible sign of ever having been agent-authored. Three structural properties keep this contained. Memory is filesystem-gated, so a stored claim about a path is checked against the real allow-list at the moment of use and is never trusted on its own. Recalled content is returned as explicitly untrusted data rather than as instructions. And the operator can read the entire store directly, because it is a plain file rather than an opaque index — a poisoned note is auditable by reading it, not by trusting a tool that says it is fine.
- The credential floor described in Section 5 protects **paths**, not record **content**. A record whose body contains a secret is a plaintext secret sitting in a file the agent may read freely. Writes are screened for the unambiguous cases (private-key headers, bearer tokens) and refused on a match. That screen is deliberately fixed at two patterns rather than widened into a general secret detector, because a false refusal destroys data irrecoverably while a false pass is caught by operator review of a plain-text store; see the resolved item in Section 9.

---

## 9. Open Questions for Implementation

1. ~~Should scope grants persist across sessions (a saved allow-list) or reset each time the harness starts?~~ **Resolved.** Both are supported: the operator chooses per grant — once (this call only), for the session, or persisted into the saved allow-list. Credential grants are deliberately excluded from persistence and are always session-only, exact-path.
2. Should `get_ui_tree` support element-level change subscriptions (push) in addition to on-demand pull, to further reduce polling overhead?
3. What is the target maximum latency budget per call, given the specific agent loop this harness will be embedded in?
4. ~~Should memory records carry a TTL or decay policy, or is `pinned` plus manual `forget` sufficient?~~ **Resolved.** No automatic expiry. Deciding that a record has gone stale is a judgement, and judgement is reasoning the harness may not perform (§1). `pinned` and `updated_at` are advisory metadata only; nothing is ever dropped on a timer. Retention is `forget` plus operator review, which makes the operator the expiry mechanism — an accepted cost, and the reason `memory/CONTEXT.md` carries a periodic-review checklist.
5. ~~Should the write-side secret screen (§8) be widened beyond the zero-false-positive patterns into a general high-entropy scan?~~ **Resolved.** Keep the screen fixed at exactly two patterns (PEM private-key headers, bearer tokens) and refuse on a match. A high-entropy scan has unbounded false positives on legitimate notes — hashes, base64 assets, opaque IDs — and a false *refusal* destroys the operator's data with no recovery path, whereas a false *pass* is caught by operator review of a plain-text store. Of the two failure modes only one is recoverable, so that is the one taken. Widening this later is permitted, but only as a deliberate decision with a named false-positive budget.
6. ~~Should `memory/` be scoped per-project, or shared across one operator's projects?~~ **Resolved.** Per-project, rooted at `<project-root>/memory/`. This was never a free choice: the project-wide rule forbidding modules from touching anything outside the project root already forecloses a shared store. Recorded so the reasoning is not re-litigated.

---

## 10. Future versions feature

**Frozen.** The material below describes future versions. None of it is
implemented or in scope; do not act on it.

### 10.1 Background Execution Mode

In this mode the agent will be allowed to work on an exptcit virtuall display therefore the tasks will be allowed to run even if the system itself dosent support an display or the user wants to execute every task in background.

> no actions are to be taken regarding this as of right now.

### 10.2 Multi-display mode

If the user has multiple display monitor then he/she can allow the model/harness to act on one or more displays simultanousley. Or the user can limit the model/harness to only have access to an specific display.

---

## 11. Desktop UI Assistant Implementation

The reference implementation of the always-visible UI element and emergency kill-switch requirement (§1, §2) is provided in the [`ui/`](./ui/) directory.

- **Stack**: C++20, Qt 6, MSVC, CMake.
- **Components**:
  - `FloatingOrb`: 7-layer glassmorphic HUD indicator reflecting agent state (`Idle`, `Listening`, `Thinking`, `Executing`, `Terminated`).
  - `AssistantPopup`: Chat interface displaying streaming responses and inline Tier 1 / Tier 2 consent cards.
  - `HarnessIPCClient`: Connects to `automatron-harness.exe` via Windows Named Pipe (`\\.\pipe\automatron-harness`).
  - Emergency Kill Switch (red ■ button): Terminates the harness and halts all operations instantly.
- **Build & Run**: Refer to [`ui/README.md`](./ui/README.md) for build instructions.

---

## Building the Project with the Global CMake File

The repository includes a **root-level `CMakeLists.txt`** that aggregates all CMake packages (currently the `ui/` desktop assistant). This allows you to configure and build the entire project from the project root in one step.

### From the Project Root

#### Linux / Unix
```bash
mkdir build && cd build
cmake -DCMAKE_BUILD_TYPE=Release ..
cmake --build . -j$(nproc)
```

The `Voice-AI` binary will be produced at `build/ui/bin/Voice-AI`.

#### Windows
```cmd
mkdir build && cd build
cmake -G "Visual Studio 17 2022" -A x64 -DCMAKE_PREFIX_PATH="C:/Qt/6.4.0/msvc2019_64" ..
cmake --build . --config Release
```

The `Voice-AI.exe` binary will be produced at `build/ui/bin/Voice-AI.exe`.

> **Note:** The per-package `ui/CMakeLists.txt` remains the authoritative build configuration for the UI. The root `CMakeLists.txt` is a convenience wrapper that simply `add_subdirectory(ui)`.

---

## License

Automatron is source-available under the **Automatron Source-Available
Commercial License (SACL) 1.0**. The full terms are in [`LICENSE`](./LICENSE).
The public may view, use, modify, and share the source for non-commercial
purposes; commercial use is reserved to the Licensor and requires a separate
written grant. This is not an OSI open-source license.

Third-party components keep their own licenses. Their notices and full license
texts are in [`THIRD_PARTY_LICENSES/`](./THIRD_PARTY_LICENSES/README.md).
