# 0018: Two model tiers: a local closed-candidate grounder and a BYO-key planner

- Status: accepted
- Date: 2026-11-04

## Context

_Settled by: cost, latency, and bundleability._

Jev is the reference shape and it is a **discriminative** model: typed
questions in, distributions out. It cannot emit an arbitrary node id, and a
model that could would be free to hallucinate one. Closing the candidate list
turns actuation into ranking, which is exactly the cheap model's shape and
gives a confidence value *before* an irreversible click. The planner is then
reserved for planning, disambiguation, and argument generation.

BYO key keeps the product backend-free: no account, no billing, no uptime, and
no prompt retention on our side.

## Decision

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

## Alternatives considered

- **Planner-only.** Simplest and most reliable, but pays a network round trip
  and tokens per click. Kept as the fallback, never removed.
- **Local model over the raw tree emitting a node id.** Needs a generative or
  span-extraction model — bigger, slower, and able to invent ids.
- **Vendor proxy.** Best onboarding, but adds auth, billing, rate limits, and
  a data-processing relationship the product does not want.
- **Bundle Jev itself.** Proprietary; cannot ship in a closed-source product.
- **Local big model.** Installer size and quality make it a later option.

## Consequences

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

**What would change our mind.**

A local model that is both bundleable and good enough to plan would remove the
planner. Nothing in the near term suggests that.
