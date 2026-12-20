# 0041: The client event keeps the unboxed daemon payload

- Status: accepted
- Date: 2026-12-13

## Context

The desktop UI contract fixes the shape of `ClientEvent` as
`{ Connected, Disconnected, Daemon(HarnessEvent), SpawnFailed(String) }`. Clippy's
`large_enum_variant` lint reports that the `Daemon` variant is at least 296 bytes
while `SpawnFailed` is 24, and asks for `Daemon(Box<HarnessEvent>)` to shrink the
enum to the size of its largest non-payload variant.

Every `ClientEvent` crosses one channel from the socket reader task to the Tauri
bridge, one event at a time. The extra 296-byte move is not on a hot path, and
boxing would add an allocation per streamed event for a shape the contract names
explicitly.

## Decision

Keep `Daemon(HarnessEvent)` and allow `clippy::large_enum_variant` on
`ClientEvent` with `#[allow(clippy::large_enum_variant)]`.

## Alternatives considered

Box the payload, as clippy suggests. Rejected because the contract states
`Daemon(HarnessEvent)`, the channel is not allocation-sensitive, and a box adds an
indirection every consumer must dereference.

Shrink the `HarnessEvent` variants themselves. Rejected as a wider change with no
measured benefit: the events mirror the daemon envelope and are decoded once.

## Consequences

The lint is silenced at the one enum it applies to. If the event channel or the
payload shape changes, revisit this decision rather than copying the allow.
