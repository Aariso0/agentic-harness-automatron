# 0020: Consent: reads run free, every mutation prompts with its exact target

- Status: accepted
- Date: 2026-11-04

## Context

_Settled by: the unit of consent must match the unit of harm._

"The agent may use the computer" is not consent; a specific click, a specific
write, and a specific command are. Reads are reversible and cheap, mutations
are not. Per-capability session grants keep multi-step tasks usable without
turning every click into a dialog, while the shell and third-party rules cover
the cases where a single mistake is expensive.

## Decision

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

## Alternatives considered

- **Per-task approval** (approve a plan, run to completion). Fast, but one bad
  plan can delete files; untenable for a product that ships shell.
- **Risk-tiered prompt** (free reads and UI inspection, per-session writes,
  always-prompt shell/credentials). Close, but the chosen split is stricter and
  the shell/third-party rules already cover the dangerous cases.
- **No prompts.** Indefensible with shell and filesystem access.

## Consequences

- `ConsentRequest` grows generic fields (`session`, `server`, `tool`,
  `target`, `args_summary`, `risk`, `provenance`), while `path`/`operation`
  stay populated for filesystem tools so the current Qt card keeps working.
- The permission engine gains a per-tool risk class, separate from the
  allow/deny lists; a tool with no class is treated as a mutation.
- Consent decisions, grants, and denials are audited synchronously with the
  request id and the answering client.
- A multi-step task pays one prompt per capability, not per action, once a
  session grant exists.

**What would change our mind.**

Nothing about reads-free/mutations-prompt. If session grants prove to leak
across capability boundaries in testing, the fix is narrower grants, not fewer
prompts.
