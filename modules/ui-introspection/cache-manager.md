---
name: cache-manager
description: Revision-stamped freshness window for UI snapshots.
status: implemented
last-updated: 2026-10-19
---

# Module: cache-manager

## Responsibility
Guards against repeated expensive tree walks using a short-lived cache.
Tracks tree revisions to detect and report staleness.

**Code:** [`crates/ui-introspection/src/cache.rs`](../../crates/ui-introspection/src/cache.rs)
(`TreeCache`). Tests: unit tests in-file + conformance
[`r11_caching.rs`](../../crates/ui-introspection/tests/conformance/r11_caching.rs)
(R11.1–R11.5). Specs: [`docs/requirements.md`](../../docs/requirements.md) R11,
[`docs/decisions.md`](../../docs/decisions.md) D8 (status: *proposed* — TTL is a guess).

## Exact Stack
- `std::sync::RwLock` (Standard Library)
- `std::sync::atomic::AtomicU64` (Standard Library)
- `std::sync::Arc` (Standard Library)
- `std::time::{Duration, Instant}` (Standard Library)

No new dependencies — std only, satisfying D9 and the permissive-only
licence policy (the project is source-available commercial).

## Why this shape
- **Staleness Detection:** Every cached tree is associated with a monotonic `revision` number. A caller can immediately tell if the tree they are holding is current or has been invalidated by a recent action. Exposed as `revision()` and `is_current(held)`.
- **Latency Budgeting:** Implements a very short TTL (default 50 ms, `DEFAULT_TTL`). This is long enough to collapse duplicate calls within a single agent turn, but short enough that human-speed UI changes (like a menu opening) are detected almost instantly. Configurable via `TreeCache::with_ttl` (server config); `Duration::ZERO` = never retain, a deterministic mode for tests.
- **Explicit Invalidation:** Provides an `invalidate()` method returning the new revision. This is called by the input layer after every action (click, type), forcing a fresh walk regardless of the TTL.
- **Error-Free Caching:** Strictly follows the rule "Never cache errors." `get_or_try_fetch(fetch)` propagates `Err` before any lock is taken — structurally incapable of storing a failure, and the revision does not move.
- **Walk outside the lock:** The injected fetch closure runs without holding the `RwLock`, so a slow backend never blocks readers that are about to miss anyway.

## Connections
- Consumes: a walk closure — `get_or_try_fetch(|| tree_walker.run(...))`. No compile-time dependency on `tree-walker` or `encoder`; this is why the module landed ahead of pipeline order. Caches the final `UITreeNode` (stamps its own `revision` into the payload's `revision` field on store, so counter and payload can never disagree).
- Produces: cached `Arc<UITreeNode>`, or the miss that triggers a new `tree-walker` run. `invalidate()` is driven by the input layer via the server's `invalidate` method ([`docs/protocol.md`](../../docs/protocol.md) §`invalidate`).
- Wiring: **not yet connected** — no walker/encoder/server exist. Seams are documented in the `cache.rs` module header; do not add speculative hooks.

# Excluded
- Does not perform the tree walk itself (delegated to `tree-walker`).
- Does not manage the IPC transport (delegated to the server shell).
- Does not decide *when* to invalidate (the input layer's job, R11.3).

# Implementation Notes
- **Revision Tracking:** The `AtomicU64` revision is bumped on every successful stored walk and every explicit invalidation — never on an error. It is bumped **before** the entry is published/cleared (under the write lock) so an outside observer never sees counter and payload disagree.
- **Thread Safety:** Uses `RwLock` to allow multiple concurrent readers (e.g., multiple `find_element` calls) while ensuring exclusive access for the writer (the walker). Snapshots are shared via `Arc` — a cache hit clones a pointer, not a 4k-node tree. Lock poisoning is tolerated via `PoisonError::into_inner`: a poisoned cache costs one redundant walk, never corrupt data.
- **Entry timestamp:** Each `Entry` carries `stored_at: Instant` — an elaboration on D8's sketch (which omits it); TTL expiry is impossible without it.
- **Tuning:** The TTL is configurable via `with_ttl` for tuning against measured OS latency. The 50 ms default is unmeasured (README open question 2); do not silently change it — tune against a measurement and record it.
