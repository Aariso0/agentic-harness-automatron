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

The harness is not itself the agent. It does not make decisions, plan, or reason — it only exposes primitives and enforces the permission boundary. All intelligence lives upstream, in the controller.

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
└─────────────────────────────┘
```

**Layers, top to bottom:**

1. **Controller.** The AI agent itself. Owns all planning and decision-making; treats the harness purely as a set of callable primitives with no hidden side effects.
2. **Harness — Permission & Consent Layer.** Intercepts every `read_file`, `write_file`, `list_directory`, and `execute_command` call and checks it against the current allow-list (§5.1). Out-of-scope calls are routed to `request_access` (§5.2) rather than failing outright, and calls against high-risk or denied paths are routed to the Credential Gate (§5.3) instead. This layer does not sit in front of §4.2 or §4.3, since those carry no filesystem risk (§5.4).
3. **Harness — Capability Groups.** The three function groups defined in §4, exposed as stable, narrow contracts regardless of how their underlying dependencies (UI-tree extraction, input injection) are implemented (§1.1).
4. **Harness — Session Lifecycle.** Manages the background process itself: `start_session`, `stop_session`, and `get_session_status` (§7), plus the always-visible status UI element and the global kill shortcut required by §1(4–5). This is the only layer with a persistent runtime footprint; the capability groups above it are stateless per call.
5. **Host OS / Subsystems.** The opaque, pre-existing dependencies from §1.1 — the real filesystem/process layer, the accessibility-tree walker, and the HID-level input driver. The harness treats these as black boxes and only guarantees the shape of what it re-exposes upstream.

**Control flow:** a typical perception-action step is `get_ui_tree`/`find_element` (read state) → controller reasons → `click`/`type_text`/`key_combo` (act) → optional `find_element` checkpoint to confirm the action landed, per the batching/interrupt model in §6. File and command calls follow the same call-then-confirm pattern but pass through the consent layer first when out of scope.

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

---

## 9. Open Questions for Implementation

1. ~~Should scope grants persist across sessions (a saved allow-list) or reset each time the harness starts?~~ **Resolved.** Both are supported: the operator chooses per grant — once (this call only), for the session, or persisted into the saved allow-list. Credential grants are deliberately excluded from persistence and are always session-only, exact-path.
2. Should `get_ui_tree` support element-level change subscriptions (push) in addition to on-demand pull, to further reduce polling overhead?
3. What is the target maximum latency budget per call, given the specific agent loop this harness will be embedded in?

---

## 10. Future versions feature

Note for any AI agents : DO NOT read past this point.

Ignore all the future version features currentley. 

### 10.1 Background Execution Mode

In this mode the agent will be allowed to work on an exptcit virtuall display therefore the tasks will be allowed to run even if the system itself dosent support an display or the user wants to execute every task in background.

> no actions are to be taken regarding this as of right now.

### 10.2 Multi-display mode

If the user has multiple display monitor then he/she can allow the model/harness to act on one or more displays simultanousley. Or the user can limit the model/harness to only have access to an specific display.