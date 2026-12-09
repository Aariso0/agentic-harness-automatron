---
module: model-runtime
status: drafted
consumes: [ui-action-candidate, agent-plan]
produces: [grounding-score, model-status]
last-updated: 2026-11-03
---

# What it does
Runs the bundled **local decision grounder** and turns a closed candidate list
into a probability distribution over those candidates. It is a scoring service:
one forward pass, no free-text generation, no tool calls, no planning. A low
score is a normal outcome that escalates to the remote planner.

# In Use
- [llama-cpp-2](https://crates.io/crates/llama-cpp-2) — llama.cpp bindings. Loads
  a GGUF model, evaluates the prompt, and exposes per-token logits so the
  candidate scores are comparable in one forward pass.
- [llama.cpp](https://github.com/ggml-org/llama.cpp) — the runtime underneath the
  binding; built with the CPU backend and optional Vulkan. MIT.
- [tokio](https://tokio.rs/) — the model lives on a blocking worker; the async
  side only sends work and waits with a deadline.
- [tokio-util](https://docs.rs/tokio-util/) — cancellation and the idle unload
  timer.
- [serde](https://serde.rs/) / [serde_json](https://docs.rs/serde_json/) — the
  candidate prompt and the score report.
- [sha2](https://crates.io/crates/sha2) + [minisign-verify](https://crates.io/crates/minisign-verify)
  — model artefact integrity and publisher signature before load.

### License audit
Checked 2026-11-03 against the crates.io registry API and the upstream
repositories. Project model: **source-available, commercial under SACL 1.0**.

| Item | License | Verdict | What it means here | Action |
|---|---|---|---|---|
| llama-cpp-2 0.1.160 | `MIT OR Apache-2.0` | Allowed | Elect MIT. 0.x: pin exactly. | None |
| llama.cpp (vendored by the binding) | `MIT` | Allowed | MIT only. | None |
| NanoJev 0.6B weights | `MIT` | Allowed | Bundleable. Verify the model card before ship. | None |
| Qwen2.5-0.5B weights (fallback) | `Apache-2.0` | Semi-usable | Apache only; carry the licence and NOTICE. | Record in `_shared/NOTICE.md` if used |
| sha2 / minisign-verify | `MIT OR Apache-2.0` / `MIT` | Allowed | Elect MIT. | None |

Jev itself is proprietary and is **not** bundled. The closed-candidate contract
is modelled on it; the weights are not.

# Excluded
- **A generative model over the raw tree.** A model that emits a node id can
  hallucinate one, and a bigger model that can read the whole tree defeats the
  token budget. Candidates are enumerated by the harness; the model only scores.
- **Planning, tool calls, and multi-turn reasoning.** Those are `agent`.
- **Network access.** The runtime never phones home. Model download is
  `packaging`'s job, with a signature check before the file is moved into place.
- **GPU as a requirement.** CPU is the baseline; Vulkan offload is detected at
  startup and used when present.
- **A second model format.** GGUF only. Supporting ONNX and GGUF doubles the
  loader, the quantisation matrix, and the support surface.

# Exact Stack
| Concern | Choice | Version | Why |
|---|---|---|---|
| Inference | `llama-cpp-2` | `=0.1.160` | Per-token logits in-process; no sidecar HTTP hop. 0.x, so exact. |
| Weights | NanoJev 0.6B (GGUF) | pinned by SHA-256 | MIT, 0.6B, discriminative shape. Gate 2 decides whether it loads; see "Open Questions". |
| CPU baseline | x86_64, AVX2 | — | The supported floor; measured in Gate 2. |
| GPU (optional) | Vulkan | runtime-detected | One backend that covers Intel, AMD, and NVIDIA; CUDA is not a v1 requirement. |
| Artefact integrity | SHA-256 + minisign | — | A model that loads without a signature check is remote code with extra steps. |
| Storage | `~/.local/share/automatron/models/` | — | Per-user, not in the package; a model update does not need a root package upgrade. |

# File & Folder Layout
```
crates/model-runtime/
  Cargo.toml
  src/lib.rs        ← Grounder facade: load(path), score(task, candidates)
  src/loader.rs     ← GGUF load, SHA-256 + signature verification, warm/unload
  src/prompt.rs     ← candidate serialization; fixed, auditable template
  src/score.rs      ← logit extraction, softmax over candidate tokens
  src/calibrate.rs  ← threshold from the eval report; no hard-coded guess
  tests/            ← 50-case eval harness; missing-model and bad-signature paths
models/             ← not in git; fetched by packaging, verified on load
```

# Setup Sequence
1. Read `$XDG_DATA_HOME/automatron/models/<id>.gguf` and its `.minisig`. Verify
   the signature and the SHA-256 pinned in the release manifest; refuse to load
   on mismatch with a typed `ModelUnverified`.
2. Load on a blocking worker (`spawn_blocking`). The agent loop must never block
   the UI or the gateway.
3. Build the prompt: task, the ≤32 candidates (`node_id`, role, name, allowed
   actions, app), and a fixed instruction. No tree, no coordinates, no tool
   catalog, no memory — the grounder sees only what it must score.
4. Score the candidate marker tokens in one pass; return `{candidate_scores,
   top1, confidence, model_id, latency_ms}`.
5. If confidence is below the calibrated threshold, return `BelowThreshold`.
   The agent escalates; this module does not call the planner itself.
6. Unload after 10 minutes idle; reload on the next request. Never hold two
   models resident.

# Why this shape
- **Discriminative, not generative.** Scoring a closed list is one forward pass
  and gives a calibrated confidence before an irreversible click. Asking a small
  model to generate an id is a different, larger, less reliable problem.
- **Candidates come from the harness.** The shortlist is deterministic
  (actionable role, visible, enabled, on-screen, token overlap, recency). The
  model cannot widen it, so a bad model can pick the wrong item but cannot make
  the harness click something that was never offered.
- **The threshold is measured.** 0.6 is a starting point, not a fact. The eval
  report ships with the release and the constant is derived from it.
- **Planner-only works.** The product must pass the same suite with no model
  installed. A missing model degrades latency, not capability.

# Connections
- **Consumes:** `ui-action-candidate` from `ui-action`; the task from `agent`.
- **Produces:** `grounding-score` (the distribution and the escalation verdict);
  `model-status` (not installed / downloading / ready / failed) for the UI.

# Open Questions
Operator decision: confirm the Qwen2.5-0.5B fallback is acceptable if Gate 2
shows NanoJev is not GGUF-loadable. The contract does not change either way.

# Implementation Notes
- **One template, no improvisation.** The candidate prompt is a fixed string
  with placeholders. A model-specific chat template that changes per request is
  how scores stop being comparable.
- **Logits, not generated text.** The score is read from the candidate marker
  tokens; the runtime does not decode a sentence and parse it.
- **Latency budget.** p95 decision under 300 ms on the CPU baseline (Gate 2).
  A miss is an escalation, not a longer wait.
- **No credential material.** Candidate names come from the tree and may contain
  secrets typed into a field; the harness redacts credential-material patterns
  before the list is built, and the model never sees a filesystem path.
