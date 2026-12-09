# Design Decisions

Each entry is a real fork that was resolved, with the reasoning. The next
person should not have to re-derive them.

**Format:** what was decided, what the alternatives were, why this one, and what
would change our mind.

Status values: **adopted** · **proposed** (needs confirmation) · **superseded** ·
**open**.

---

## D1 — Read-only crate, action verbs not wrapped

**Status:** adopted · **Settled by:** safety

### Decision

The `UiBackend` trait and the crate's public API expose **reads only**. No
method clicks, types, moves a pointer, sends a key, or otherwise mutates screen
state — not behind a feature flag, not "for internal use."

The candidate engine ships `press`, `type_text`, `set_value`, `toggle`, and
friends. That capability is **not wrapped**.

### Why

Read-only here is a **safety property, not an API preference**.

The caller's emergency stop works by clearing its queued actions. An action
issued from the read path sits **outside that queue** — so the emergency stop
would not stop it. This crate is the read half of a perception-action loop and
nothing else; input injection belongs to a separate component that owns action
sequencing, batching, and the stop.

A read-only crate that can click is not a read-only crate.

### How it is enforced

Structurally, not by convention: the trait has no mutating methods, so the
capability cannot be reached through it. A review checklist item, not a comment.

### What would change our mind

Nothing within this crate's scope. If a future requirement needs to mutate
screen state, it belongs in a different crate with its own gate and its own stop.

---

## D2 — Engine-agnostic `UiBackend` trait

**Status:** adopted · **Settled by:** the engine gate is unresolved

### Decision

All platform access goes through one trait:

```rust
pub trait UiBackend: Send + Sync {
    fn desktop_root(&self) -> Result<NodeRef>;
    fn children(&self, node: NodeRef) -> Result<Vec<NodeRef>>;
    fn properties(&self, node: NodeRef) -> Result<RawNode>;
    fn find(&self, selector: &CompiledSelector) -> Result<Vec<NodeRef>>;
}
```

### Why

The engine decision is **open**. Writing stages 2–8 directly against a specific
engine's API would mean rewriting them when the gate resolves, and it would mean
they cannot be tested until the engine lands.

The trait keeps the engine swappable and keeps every stage testable against the
fixture backend meanwhile.

### Cost, stated plainly

An abstraction over three genuinely different platforms can end up modelling the
lowest common denominator. **Watch for this.** If `UiBackend` grows awkward
accommodations, that is a signal the trait is wrong, not that the platforms are
awkward.

---

## D3 — `find()` is an optional trait method

**Status:** adopted · **Settled by:** performance vs. correctness

### Decision

`find()` is optional. A backend implementing it natively gets a large speedup; a
backend returning `None` falls back to walk-and-filter.

**Both paths must produce identical results.** That equivalence is a conformance
test (R10), not a nice-to-have.

### Why

On some platforms a native locator is orders of magnitude faster. But a fast path
that is subtly different is **worse than no fast path**, because the divergence
is invisible until it acts on the wrong element.

Making the fast path optional lets a simple backend be simple while still
permitting a fast one — and the equivalence test means "fast" never becomes
"wrong."

### What would change our mind

Nothing. A mandatory fast path with no fallback would make every platform's worst
case the project's worst case.

---

## D4 — Synthesized `NodeId` = structural path + content hash

**Status:** adopted, **pending Q1** · **Settled by:** OS identity is not stable

### Decision

```rust
NodeId = (structural_path, content_hash)
        e.g. 0.3.1.7          e.g. h(f9a2c1)
```

Ids are assigned **before pruning**, so pruning never shifts them.

### Why

Three things need node identity, and no OS provides it:

1. `get_ui_tree(root_id?)` takes an optional subtree root — there must be
   something to pass.
2. Diffs — "return only what changed."
3. **Post-action checkpoints** — after an action, "is this specific element still
   here and in the same state?" That is one element addressed across two calls.

Raw OS handles do not survive: UIA elements re-resolve from a runtime-id; an
`AXUIElementRef` is valid only while the app's state is unchanged; AT-SPI2 D-Bus
object paths can be recycled. And the candidate engine's locators re-resolve on
**every call**.

So we must synthesize identity ourselves. The content hash is what distinguishes
siblings at the same index after a shift — without it, `0.3.1.7` holding a
*different* button would be reported as unchanged.

### Cost, stated plainly

**Structural ids are not stable across tree mutations.** Insert a node near the
top and every path below it shifts.

- **Sound** for the checkpoint case: seconds apart, one element, small mutation.
  That is the intended use.
- **Not sound** for long-lived references. Nothing may treat a `NodeId` as valid
  minutes later.

This limitation is inherent to path-based addressing, **not a bug to be
discovered in production.** It is recorded in R6.5 so it is a stated constraint
rather than a surprise.

### What would change our mind

If the engine gate's Q1 returns **yes** — a genuinely stable handle — prefer it,
and keep this as the fallback.

---

## D5 — Id-graph wire format, not nested subtrees

**Status:** adopted · **Settled by:** payload size and diffability

### Decision

Nodes serialize as a **flat array**, with children referenced by id.

### Why

Two reasons, both load-bearing:

1. **Size.** A pruned parent does not re-serialize its children, and no subtree
   is ever duplicated.
2. **Diffability.** Diffing two snapshots becomes a set operation over ids
   instead of a tree comparison.

### Cost

Less pleasant to read by hand. `jq` handles it; the CLI has a `--pretty` mode
that reconstructs a tree for humans.

---

## D6 — `Option<T>` for every OS-reported property

**Status:** adopted · **Settled by:** information loss

### Decision

Every property the OS reports is `Option<T>`. `None` means "the OS did not
report it." `Some(false)` means "the OS reported false." **There is no default
value anywhere in the node model.**

### Why

These are different facts. Conflating them is how a caller ends up acting on a
disabled element because `checked: false` was really `checked: unknown`.

The same principle produces two hard rules:

- **A typed error is never an empty result.**
- **Truncation is never silent.**

### Cost

Verbose. `#[serde(skip_serializing_if)]` is **not** used — absent keys would
reintroduce exactly the defaulting ambiguity this decision removes.

---

## D7 — Typed errors, never empty results

**Status:** adopted · **Settled by:** failure indistinguishability

### Decision

Every failure is a distinct typed variant. An empty success is never a way to
report failure.

### Why

A caller that cannot distinguish "extraction failed" from "there is nothing
there" will conclude the screen is empty — and then either do nothing, or do
something unpredictable.

There is no partial credit here: a caller that guesses wrong is *more* likely to
be dangerously wrong than one that got an explicit error.

### Cost

More error variants to carry. Worth it — this is the single highest-leverage
safety property in the crate.

---

## D8 — Revision-stamped cache, ~50 ms, explicit invalidation

**Status:** proposed (TTL is a guess) · **Settled by:** staleness must be visible

### Decision

```rust
pub struct TreeCache {
    tree:     RwLock<Option<UITreeNode>>,
    revision: AtomicU64,
    ttl:      Duration,      // default 50ms
}
```

- Every response carries a monotonically increasing `revision`.
- The caller calls `invalidate()` **after every action**.
- The TTL is a **fallback**, not the refresh mechanism.
- **Errors are never cached.**

### Why

A cache here is a **correctness trade, not a free win.** Stale UI state causes a
caller to act on a screen that has moved.

Revision-stamping makes staleness **detectable** rather than silent: a caller can
always tell whether what it holds is current. Actions drive refreshes because
actions are the only thing that reliably changes the screen; TTL exists only to
collapse duplicate calls within a single action.

### Why 50 ms is a guess

Long enough to collapse duplicate calls inside one action; short enough that a
human-speed UI cannot meaningfully diverge. **This has not been measured.**
It is a starting point to tune against [open question 2](../README.md#open-questions).

### What would change our mind

If the engine gate's Q4 finds change events, TTL becomes a genuine fallback and
`revision` becomes the change counter.

---

## D9 — Core crate has no I/O dependencies

**Status:** adopted · **Settled by:** testability

### Decision

`ui-introspection` (core) depends on nothing but `serde`, `serde_json`, and
`thiserror`. No transport, no socket, no CLI, no config-file crate.

```
ui-introspection-server        ──depends on──►  ui-introspection
ui-introspection-cli           ──depends on──►  ui-introspection
backend-linux                  ──depends on──►  (its own engine deps; nothing here)
ui-introspection               ──depends on──►  (nothing but serde, serde_json, thiserror)
```

### Why

Not stylistic. This is the only way to get CI coverage on a project whose entire
subject is a thing you cannot see in a test runner. Every one of the eight stages
is testable with **no display and no network** because of this rule.

The third line is the load-bearing one, and it was added after D16: the platform
engine dependency lives in its **own crate**, so the core never grows a `use
atspi;`. `cfg(target_os)` inside the core would have been the alternative, and it
is the thing this rule exists to prevent.

### Cost

The core cannot read its own configuration. It takes a `TreeBudget` and a
backend from its caller. That is correct — configuration is the caller's concern.

---

## D10 — Fixture backend is mandatory, not optional

**Status:** adopted · **Settled by:** the same reason as D9

### Decision

`backend/fixture.rs` ships synthetic trees and implements `UiBackend`. It is
part of the deliverable, not a test convenience to add later.

### Why

Without it there is no way to test stages 2–8 in CI, and a crate testable only
by staring at a screen **will rot** — the bugs it accumulates will be the ones
that only appear on someone else's desktop, once, unreproducibly.

It also makes the engine gate genuinely deferrable: the spike can be
time-boxed properly because the crate does not depend on it.

---

## D11 — Hidden nodes included; collapsed subtrees excluded by default

**Status:** proposed · **Settled by:** payload size vs. coverage

### Decision

- A **hidden element** is included in the snapshot, marked `visible: false`.
- Children of a **collapsed container** are excluded by default.
- The second is overridable per query.

### Why

The asymmetry is deliberate. A closed menu is a small hidden node whose children
are worth reporting. A collapsed 5,000-row tree view is a context explosion.
Both are "hidden"; they are not the same problem.

The first rule keeps the information available without inflating the payload —
a hidden node is one node, not a subtree.

### What would change our mind

If measurement shows callers routinely need collapsed subtrees, the default
flips. **This is [open question 3](../README.md#open-questions) and it is not
settled.**

---

## D12 — Engine pinned with an exact `=` version

**Status:** adopted · **Settled by:** 0.x semver

### Decision

If the candidate engine is adopted, pin it exactly:

```toml
xa11y = { version = "=0.15.1", default-features = false }
```

And re-audit the licence at that exact version.

### Why

**0.x makes `^` unsafe**: in a 0.x series, `0.15 → 0.16` is a breaking change by
semver convention. A caret range on a 0.x crate is not "patch-level updates only"
as people assume — it is "any minor bump, which is breaking."

"Latest" on such a crate is a build-time accident waiting to happen.

`default-features = false` because `default = ["cli"]` ships a CLI binary that a
library consumer has no use for.

---

## D13 — Mark untrusted content, never sanitize it

**Status:** proposed · **Settled by:** sanitizing mangles legitimate UI

### Decision

On-screen text is attacker-controlled — web pages, email bodies, document
content, other applications' labels. Text-bearing fields carry an `untrusted`
marker (`u` on the wire node). **Content is marked, not scrubbed.**

### Why

Escaping or filtering a name field mangles legitimate UI and breaks the caller
for **no safety gain** — the text still reaches the caller's context, now
corrupted and therefore less able to be reasoned about.

Marking is the correct layer: it lets the receiving system decide, which is
where that decision belongs.

### The gap this fills

A comparable durable memory store in the systems this design draws on tags its
records as untrusted data, wraps briefings in delimiters, and screens writes for
credential material. **That discipline does not currently cover on-screen
text** — even though this crate's *entire output* is third-party text with no
layer in between.

That asymmetry is worth closing deliberately rather than discovering later.

### What would change our mind

Nothing about the principle. **The exact scheme is unsettled** — it affects
whatever consumes this crate, so it is [open question 5](../README.md#open-questions)
and not a unilateral call.

---

## D14 — Untrusted text includes secrets

**Status:** open · **Raised:** 2026-09-30

### Decision

**None yet.** Raised, not resolved.

### The issue

A snapshot is a **durable copy of whatever was on screen**. Password fields
render dots — but text fields do not. If someone types an API key, a one-time
code, or a credential into a plain text field, that value is in the payload, in
the cache, and in anything that logs the response.

The untrusted-content discipline (D13) marks *who wrote it*. It does not address
*how sensitive it is*, and those are different problems.

### What needs deciding

1. Does the OS expose a way to know a field is sensitive? (AT-SPI2 and UIA both
   have some notion; verify rather than assume.)
2. If so, does the value get masked, omitted, or marked with a sensitivity
   level distinct from untrusted origin?
3. If not — is masking the default value of any `password`-role field enough,
   or is that also insufficient?
4. Does the same apply to `StaticText` near a password field, or is that overreach?

### Recommendation

Mask the value of any `password`-role field, and never serialize a masked value
back in a form that could be mistaken for the real one. Add the requirement to
[`requirements.md`](requirements.md) and write the conformance test **with** the
implementation, not after.

> This is raised rather than decided because it is a question about what
> consumers are willing to receive, and a payload that silently drops a field a
> consumer needed is its own failure mode.

---

## D15 — No reasoning in the read path

**Status:** adopted · **Settled by:** layering

### Decision

This crate extracts and reports. It does not rank, score, summarize, prioritize,
or judge whether a state change is important.

### Why

That is the caller's job. A layer that decides what matters cannot be replaced,
and cannot be reasoned about independently — and pruning already removes nodes,
so a pruning rule that *also* made a judgement call would be invisible.

Pruning removes **noise** (degenerate bounds, redundant containers). It does not
remove **relevance**. That line is the whole boundary.

### Cost

Some duplication across consumers. That is the price of a replaceable read layer.

---

## D16 — Platform engines get their own crates, outside the core

**Status:** adopted (structure) · the engine choice it enables is **still open** ·
**Settled by:** D9

### Decision

A platform backend is its own workspace crate. It holds that platform's engine
dependency and the adapter code, and the core never sees it.

```
crates/backend-linux/   ← atspi, tokio, serde_json
crates/ui-introspection/                 ← serde, serde_json, thiserror. Nothing else.
```

The first such crate is real and builds:
[`crates/backend-linux`](../crates/backend-linux/CONTEXT.md),
which walks the Linux AT-SPI2 accessibility bus and dumps a tree as JSON.

### Why

1. **D9 requires it.** The core's only dependencies are `serde`, `serde_json` and
   `thiserror`. Any adapter that talks to a platform API needs a transport and an
   async runtime — so it cannot live in the core. Keeping the engine in the
   backend crate is what makes "the core has no I/O dependencies" a fact about
   the dependency graph rather than an intention.
2. **`cfg` cannot be contained inside the core.** The alternative — `backend/linux.rs`
   behind `cfg(unix)` in the core crate — was the shape the README originally
   drew. It would put `atspi` in the core's manifest, which breaks rule 1, and it
   would make every platform's build environment a prerequisite for testing the
   other two.
3. **The adapter is replaceable in isolation.** Swapping the Linux engine touches
   one crate and its card. Stages 2–8 are untouched, which is what D2 bought.

### What this does *not* decide

**The engine gate is still open.** Adopting `atspi` for Linux is not the same
question as adopting `xa11y` for all three platforms, and this decision does not
answer it. What changed is that the **hybrid** option in
[`engine-gate.md`](engine-gate.md) §5 is no longer hypothetical — one of the two
platform backends now has a working, permissively licensed, in-workspace
implementation to build on.

Measured while writing this (2026-10-02): `atspi 0.30.0` is `Apache-2.0 OR MIT`,
MSRV 1.77.2, and its full 102-package tree is clear of every non-permissive
licence. See [`dependencies.md`](dependencies.md) §3.

### Cost, stated plainly

Four crates instead of three, and an extra workspace member per platform. The
adapter crate also needs its own conformance story, because a real accessibility
bus cannot be assumed on a CI machine — that is exactly what the fixture backend
is for, and it is why the adapter must eventually speak the core's trait rather
than its own node type.

### What would change our mind

Nothing about the crate boundary — it follows from D9. What could change is the
number of crates: if `xa11y` is adopted, the three platform crates disappear and
one engine crate takes their place. The boundary survives either way.

---

## D17 — The harness hosts the MCP servers; a separate agent process reasons

**Status:** adopted · **Settled by:** "No Logic in Harness" + install-and-run

### Decision

The product is three processes:

1. **`automatron-harness`** owns execution and the gate: permission engine,
   audit, perception and action backends, desktop sessions, and the **MCP
   host/gateway**. It never calls a model.
2. **`automatron-agent`** owns reasoning: the loop, the planner adapters, the
   local grounder, and the MCP **client**. It holds the provider credential;
   the harness never sees it.
3. **The Qt UI** stays a thin client: prompts, audio, consent cards,
   transcript, plan/tool feed, and the live view of the agent desktop.

The harness exposes **one aggregated MCP endpoint** at
`$XDG_RUNTIME_DIR/automatron/mcp.sock`, with tools namespaced `server.tool`.
First-party servers are mounted **in-process** over `tokio::io::duplex` — the
pattern `tests/mcp_e2e.rs` already proves. Third-party servers run as
sandboxed children or, optionally, remote HTTP. The stdio `automatron-mcp`
binary becomes an adapter over the same registry for external clients.

### Why

- **It preserves the written constraint.** "No logic in harness" is not a
  style note: a reasoner in the same address space as the gate can be argued
  with in-process. A typed MCP boundary is what makes refusal structural.
- **It makes the product install-and-run.** Pointing users at Claude Desktop
  or Cursor means asking them to configure servers and keys, which the product
  cannot require. One endpoint, started by the package, is part of the product.
- **Sandboxing, consent, and audit stay in one place.** The agent spawns no
  process, writes no audit record, and holds no policy. It calls tools.

### Alternatives rejected

- **Loop inside `automatron-harness`.** Simplest process model, one socket.
  Rejected: contradicts the constraint and puts the reasoner beside the gate.
- **Loop in the Qt UI.** No new binary, but C++ would own prompting, routing,
  and model clients, and the UI would become the controller.
- **External MCP client.** Zero host work, but the user configures servers and
  keys — rejected by the install-and-run requirement.
- **Agent as the MCP host.** Moves the security boundary into the reasoner and
  duplicates session state the harness already owns.

### Consequences

- Two new workspace members (`mcp-host`, `agent`), outside the gate's module
  graph.
- The harness must serve UI and agent concurrently. That is already true:
  `src/ipc/mod.rs` accepts in a loop and spawns a task per client.
- A call that needs consent blocks in the gateway until the UI answers and
  returns `ConsentRequired`/`ConsentDenied`, never an empty success.
- Candidate enumeration stays deterministic and in the harness, so hosting
  tools did not turn the harness into a reasoner.

### What would change our mind

Nothing about the split. What could change is the transport: if the agent ran
in the UI process, the split would need a different boundary, and that is a
different product.

---

## D18 — Two model tiers: a local closed-candidate grounder and a BYO-key planner

**Status:** adopted · **Settled by:** cost, latency, and bundleability

### Decision

1. **Grounder (local, bundled).** The harness enumerates a **closed candidate
   list** from the pruned tree — `node_id`, role, name, offered actions,
   bounds, app, revision. A 0.6B-class **discriminative** model scores the
   candidates in one forward pass; above a calibrated threshold the agent
   takes the argmax and calls `ui.act`. Below threshold, or with no candidate,
   it escalates.
2. **Planner (remote, user-funded).** OpenAI-compatible or Anthropic adapter,
   called with the **user's own key** from Secret Service. No vendor backend,
   no proxy, no key escrow.
3. **Planner-only is mandatory.** A missing, failed, or below-threshold local
   model degrades latency, not capability. The same fixture suite must pass
   with no model installed.
4. **The shortlist is not the model's.** Enumeration is deterministic
   (actionable role, visible, enabled, on-screen, token overlap, recency) and
   capped at 32. The model never sees a raw tree, a path, or a coordinate.

### Why

Jev is the reference shape and it is a **discriminative** model: typed
questions in, distributions out. It cannot emit an arbitrary node id, and a
model that could would be free to hallucinate one. Closing the candidate list
turns actuation into ranking, which is exactly the cheap model's shape and
gives a confidence value *before* an irreversible click. The planner is then
reserved for planning, disambiguation, and argument generation.

BYO key keeps the product backend-free: no account, no billing, no uptime, and
no prompt retention on our side.

### Alternatives rejected

- **Planner-only.** Simplest and most reliable, but pays a network round trip
  and tokens per click. Kept as the fallback, never removed.
- **Local model over the raw tree emitting a node id.** Needs a generative or
  span-extraction model — bigger, slower, and able to invent ids.
- **Vendor proxy.** Best onboarding, but adds auth, billing, rate limits, and
  a data-processing relationship the product does not want.
- **Bundle Jev itself.** Proprietary; cannot ship in a closed-source product.
- **Local big model.** Installer size and quality make it a later option.

### Consequences

- Two tools: `ui.candidates` (read, deterministic) and `ui.act` (mutation,
  gated). Both live in the harness; the agent calls them over MCP.
- Calibration is a deliverable, not a constant: the threshold is derived from a
  shipped eval report.
- Model delivery is signed data, verified before load, in
  `~/.local/share/automatron/models/`.
- **Integration risk:** a Jev-like replica may not be GGUF-loadable. If the
  local-model gate fails, ship a small instruct model doing a constrained JSON
  choice and keep the same closed-candidate contract.
- No model call sees credential material: redaction happens before the list is
  built.

### What would change our mind

A local model that is both bundleable and good enough to plan would remove the
planner. Nothing in the near term suggests that.

---

## D19 — Linux first: an isolated agent desktop plus explicit takeover, shipped as deb/rpm

**Status:** adopted · **Settled by:** "keep working while I use the machine"

### Decision

1. **Two modes, one harness.**
   - **Agent desktop (default for new work):** a nested headless compositor
     (`sway`/wlroots with a headless output) with its own seat, pointer, focus,
     and curated apps. Input via `wlr-virtual-pointer` /
     `zwp-virtual-keyboard`; no uinput and no host-seat contact. Frames via
     `wlr-screencopy` to the UI as a live view.
   - **Takeover (explicit):** act on the user's seat. AT-SPI actions first; a
     uinput absolute tablet only when the node offers no action. The indicator
     turns amber and the consent card names the window.
2. **The agent's cursor is the nested session's cursor.** Parallelism comes
   from session isolation, not from a second pointer on the user's seat.
3. **No cross-session control.** "Do X in this window" switches to takeover; it
   is a mode, not an inference.
4. **Delivery:** signed apt/dnf repository, systemd **user** units, one udev
   rule for `/dev/uinput`. No Flatpak, no Snap, no root daemon, no binary
   self-update.
5. **Baseline:** x86_64, CPU inference with optional GPU offload; Ubuntu
   22.04/24.04, Debian 12, Fedora 40+.

### Why

A seat has one pointer and one focus, and Wayland forbids global synthetic
input. A literal second logind seat needs a second DRM device a laptop does not
have. The nested compositor gives the same isolation without one: the agent has
its own seat because the user is not in it.

Flatpak and Snap are excluded on capability, not taste: neither can manage a
nested seat, run user units, nest a server sandbox, or reach `/dev/uinput`
under strict confinement.

### Alternatives rejected

- **Accessibility actions only.** Cleanest, but coverage is uneven; kept as the
  first choice per node, not the only path.
- **uinput everywhere.** Uniform, but needs elevated setup and hijacks the
  user's pointer.
- **X11-only v1.** Excludes default Ubuntu/Fedora Wayland sessions.
- **Literal logind second seat.** Second GPU or vkms plus logind policy.
- **Foreground only.** Contradicts the requirement.

### Consequences

- A new subsystem (compositor spawn, app launch, input, capture, teardown) plus
  a media channel. This is the riskiest part of v1 and needs a clean-install
  gate on two distros.
- Agent-desktop audio reaches the user's sink by default, with a mute setting
  and an indicator.
- Takeover needs `/dev/uinput` through a udev group, so install requires one
  re-login. The doctor and the installer say so.
- The server sandbox is `bwrap` + Landlock + seccomp; Ubuntu 24.04's
  unprivileged-userns restriction needs an AppArmor profile as the documented
  fallback.
- `$XDG_RUNTIME_DIR/automatron/` replaces `/tmp/automatron-harness.sock` for
  packaged builds.

### What would change our mind

If the nested compositor cannot be made reliable on a target distro, the
fallback is Xvfb + XTest with reduced native Wayland support — a smaller
promise, not a different architecture.

---

## D20 — Consent: reads run free, every mutation prompts with its exact target

**Status:** adopted · **Settled by:** the unit of consent must match the unit of harm

### Decision

1. **Reads run free** and are audited: tree reads, file reads, search, recall,
   system stats, doctor, model status.
2. **Every mutation prompts** with the exact target and arguments — click,
   type, key, scroll, write, delete, shell, clipboard write, speak. The card
   names the app, window, and node, not just a path.
3. **Session grants are per capability.** "Allow UI actions for this session"
   does not grant writes, shell, or credentials. Persistent grants are limited
   to narrow, non-destructive capabilities and stored in
   `~/.config/automatron/consent.json`.
4. **Shell is special.** The card shows the literal argv; shell gets once or
   session, never persistent.
5. **Third-party mutations always prompt,** even if the server declares the
   tool read-only, and the card shows the server id and fingerprint. Third-party
   output and descriptions are data, never instructions.
6. **A persistent grant can never widen the absolute floor.** The floor is
   checked before consent is offered, and a denial is `ConsentDenied`, never an
   empty result.

### Why

"The agent may use the computer" is not consent; a specific click, a specific
write, and a specific command are. Reads are reversible and cheap, mutations
are not. Per-capability session grants keep multi-step tasks usable without
turning every click into a dialog, while the shell and third-party rules cover
the cases where a single mistake is expensive.

### Alternatives rejected

- **Per-task approval** (approve a plan, run to completion). Fast, but one bad
  plan can delete files; untenable for a product that ships shell.
- **Risk-tiered prompt** (free reads and UI inspection, per-session writes,
  always-prompt shell/credentials). Close, but the chosen split is stricter and
  the shell/third-party rules already cover the dangerous cases.
- **No prompts.** Indefensible with shell and filesystem access.

### Consequences

- `ConsentRequest` grows generic fields (`session`, `server`, `tool`,
  `target`, `args_summary`, `risk`, `provenance`), while `path`/`operation`
  stay populated for filesystem tools so the current Qt card keeps working.
- The permission engine gains a per-tool risk class, separate from the
  allow/deny lists; a tool with no class is treated as a mutation.
- Consent decisions, grants, and denials are audited synchronously with the
  request id and the answering client.
- A multi-step task pays one prompt per capability, not per action, once a
  session grant exists.

### What would change our mind

Nothing about reads-free/mutations-prompt. If session grants prove to leak
across capability boundaries in testing, the fix is narrower grants, not fewer
prompts.

---

## D21 — Source-available commercial license (SACL 1.0)

**Status:** adopted · **Settled by:** the distribution model, recorded 2026-12-09

### Decision

The project is released under the **Automatron Source-Available Commercial
License (SACL) 1.0** (`LicenseRef-SACL-1.0`). The full text is the root
[`LICENSE`](../LICENSE).

SACL 1.0 permits the public to view, download, use, modify, and share the
source for non-commercial purposes. It reserves commercial use — selling,
commercial distribution, paid hosting, and incorporation into commercial
products — to the Licensor, Aaditya Soni. It names the Authorized Team Members
who may develop and contribute, and it preserves all third-party rights.

The old `LicenseRef-Proprietary` notice is superseded. Every workspace manifest
that inherited it now declares `LicenseRef-SACL-1.0`.

Third-party notices and full license texts are collected in
[`THIRD_PARTY_LICENSES/`](../THIRD_PARTY_LICENSES/README.md): 182 resolved Rust
crates, the Python requirements, and Qt 6.

### Why

The project needs public source visibility and non-commercial reuse without
granting commercial rights. SACL 1.0 states that split directly, keeps
copyright with the Licensor, and keeps the existing dependency policy workable.
It is not an OSI open-source license, and the documentation must not call it
one.

### Alternatives rejected

- **Stay `LicenseRef-Proprietary`.** Simplest, but grants the public nothing;
  the source-available model was the requested change.
- **A standard OSI license (MIT/Apache-2.0).** Grants commercial rights the
  Licensor does not want to give away.
- **A copyleft license (GPL/AGPL).** Forces source disclosure on distributors
  and conflicts with the commercial model.

### Consequences

- The repository is publicly viewable and non-commercially usable, but not
  open source. Docs and package metadata must say "source-available", never
  "open source".
- Commercial use requires a separate written grant from the Licensor.
- `THIRD_PARTY_LICENSES/` is a shipping artifact, not an optional folder.
- The MPL-2.0 `option-ext` dependency and the Qt LGPL-3.0 option are recorded
  exceptions; neither is relicensed by SACL.
- The `LicenseRef-Proprietary` identifier remains only in historical chat
  notes and old commits; it must not be reintroduced in manifests or docs.

---

## What we tried that did not work

*Nothing discarded yet — the engine gate is still open. Record rejections here as
they happen, with the reason. A rejected approach with a written reason saves the
next person from trying it again.*

---

## Decision index

| # | Decision | Status |
|---|---|---|
| D1 | Read-only crate, action verbs not wrapped | adopted |
| D2 | Engine-agnostic `UiBackend` trait | adopted |
| D3 | `find()` optional, equivalence enforced | adopted |
| D4 | Synthesized `NodeId` = path + content hash | adopted, pending Q1 |
| D5 | Id-graph wire format | adopted |
| D6 | `Option<T>` everywhere | adopted |
| D7 | Typed errors, never empty results | adopted |
| D8 | Revision-stamped cache, ~50 ms | proposed |
| D9 | Core crate has no I/O dependencies | adopted |
| D10 | Fixture backend mandatory | adopted |
| D11 | Hidden in, collapsed out by default | proposed |
| D12 | Exact `=` version pin | adopted |
| D13 | Mark untrusted content, never sanitize | proposed |
| D14 | Untrusted text includes secrets | **open** |
| D15 | No reasoning in the read path | adopted |
| D16 | Platform engines get their own crates | adopted |
| D17 | Harness hosts MCP servers; a separate agent reasons | adopted |
| D18 | Two model tiers: local grounder + BYO-key planner | adopted |
| D19 | Linux first: isolated agent desktop + explicit takeover, deb/rpm | adopted |
| D20 | Consent: reads free, every mutation prompts | adopted |
| D21 | Source-available commercial license (SACL 1.0) | adopted |
| D16 | Platform engines get their own crates | adopted (structure); engine still open |