# 0013: Mark untrusted content, never sanitize it

- Status: proposed
- Date: 2026-10-24

## Context

_Settled by: sanitizing mangles legitimate UI._

Escaping or filtering a name field mangles legitimate UI and breaks the caller
for **no safety gain** — the text still reaches the caller's context, now
corrupted and therefore less able to be reasoned about.

Marking is the correct layer: it lets the receiving system decide, which is
where that decision belongs.

**The gap this fills.**

A comparable durable memory store in the systems this design draws on tags its
records as untrusted data, wraps briefings in delimiters, and screens writes for
credential material. **That discipline does not currently cover on-screen
text** — even though this crate's *entire output* is third-party text with no
layer in between.

That asymmetry is worth closing deliberately rather than discovering later.

## Decision

On-screen text is attacker-controlled — web pages, email bodies, document
content, other applications' labels. Text-bearing fields carry an `untrusted`
marker (`u` on the wire node). **Content is marked, not scrubbed.**

## Alternatives considered

None recorded.

## Consequences

**What would change our mind.**

Nothing about the principle. **The exact scheme is unsettled** — it affects
whatever consumes this crate, so it is [open question 5](../../README.md#open-questions)
and not a unilateral call.
