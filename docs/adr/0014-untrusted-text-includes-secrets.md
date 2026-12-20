# 0014: Untrusted text includes secrets

- Status: proposed
- Date: 2026-10-24

## Context

_Raised: 2026-09-30._

A snapshot is a **durable copy of whatever was on screen**. Password fields
render dots — but text fields do not. If someone types an API key, a one-time
code, or a credential into a plain text field, that value is in the payload, in
the cache, and in anything that logs the response.

The untrusted-content discipline (D13) marks *who wrote it*. It does not address
*how sensitive it is*, and those are different problems.

**What needs deciding.**

1. Does the OS expose a way to know a field is sensitive? (AT-SPI2 and UIA both
   have some notion; verify rather than assume.)
2. If so, does the value get masked, omitted, or marked with a sensitivity
   level distinct from untrusted origin?
3. If not — is masking the default value of any `password`-role field enough,
   or is that also insufficient?
4. Does the same apply to `StaticText` near a password field, or is that overreach?

## Decision

**None yet.** Raised, not resolved.

**Recommendation.**

Mask the value of any `password`-role field, and never serialize a masked value
back in a form that could be mistaken for the real one. Add the requirement to
[`requirements.md`](../requirements.md) and write the conformance test **with** the
implementation, not after.

> This is raised rather than decided because it is a question about what
> consumers are willing to receive, and a payload that silently drops a field a
> consumer needed is its own failure mode.

## Alternatives considered

None recorded.

## Consequences

_Not recorded._
