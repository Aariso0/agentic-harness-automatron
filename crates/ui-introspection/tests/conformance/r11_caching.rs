//! R11 — Caching
//!
//! - R11.1 Every response carries a monotonically increasing `revision`.
//! - R11.2 A caller can always determine whether what it holds is current.
//! - R11.3 The cache is explicitly invalidated by the input layer after every action.
//! - R11.4 The TTL is short (~50 ms) and is a fallback, not the refresh mechanism.
//! - R11.5 Errors are never cached. A failure is not a result.
//!
//! Why it matters:
//! A cache over UI snapshots is a correctness trade, not a free win — stale UI
//! state causes a caller to act on a screen that has moved. Revision-stamping
//! makes staleness detectable rather than silent; explicit invalidation after
//! actions drives refreshes; TTL only collapses duplicate calls inside one turn.
//!
//! Spec: docs/requirements.md § R11; docs/decisions.md D8

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use ui_introspection::*;

/// Builds a minimal valid snapshot. The cache never inspects contents.
fn sample_tree() -> UITreeNode {
    UITreeNode {
        revision: 0,
        root: NodeId::root(),
        coord: CoordSpace::new(
            Origin::TopLeft,
            1.0,
            DisplayRect::new(0.0, 0.0, 1920.0, 1080.0),
            Rect::new(0.0, 0.0, 1920.0, 1080.0),
        ),
        nodes: vec![WireNode {
            id: NodeId::root(),
            role: Role::Window,
            name: Some("Conformance Window".to_string()),
            bounds: Some(Rect::new(0.0, 0.0, 800.0, 600.0)),
            state: NodeState::unknown(),
            children: vec![],
            visible: true,
            untrusted: false,
        }],
        report: WalkReport {
            visited: 1,
            emitted: 1,
            pruned: 0,
            skipped: 0,
            collapsed: 0,
            truncated: false,
            cutoff: None,
            elapsed_ms: 0,
        },
    }
}

/// Counter-wrapped fetch so tests can observe walk calls.
fn counting_fetch(calls: &'static AtomicUsize) -> impl Fn() -> Result<UITreeNode, ()> {
    move || {
        calls.fetch_add(1, Ordering::Relaxed);
        Ok(sample_tree())
    }
}

/// R11.1: Every response carries a monotonically increasing `revision`.
#[test]
fn r11_1_every_response_carries_monotonically_increasing_revision() {
    let cache = TreeCache::with_ttl(Duration::ZERO); // force a walk every call
    let mut previous = cache.revision();

    for _ in 0..5 {
        let response = cache
            .get_or_try_fetch(|| Ok::<_, ()>(sample_tree()))
            .unwrap();
        assert!(
            response.revision > previous,
            "revision must strictly increase with every response"
        );
        previous = response.revision;
    }

    // An explicit invalidation also moves the counter (it is a state change
    // the next response must be distinguishable from).
    let after_invalidate = cache.invalidate();
    assert!(after_invalidate > previous);
}

/// R11.2: A caller can always determine whether what it holds is current.
#[test]
fn r11_2_caller_can_determine_currency_of_held_snapshot() {
    let cache = TreeCache::new();

    let held = cache
        .get_or_try_fetch(|| Ok::<_, ()>(sample_tree()))
        .unwrap();
    assert!(
        cache.is_current(held.revision),
        "a just-fetched snapshot must report as current"
    );

    // An action happens (input layer invalidates).
    cache.invalidate();
    assert!(
        !cache.is_current(held.revision),
        "after an action the held revision must report stale"
    );

    // A refresh produces a new response; the old one stays stale.
    let fresh = cache
        .get_or_try_fetch(|| Ok::<_, ()>(sample_tree()))
        .unwrap();
    assert!(cache.is_current(fresh.revision));
    assert!(!cache.is_current(held.revision));
}

/// R11.3: The cache is explicitly invalidated by the input layer after every action.
#[test]
fn r11_3_explicit_invalidation_forces_fresh_walk_despite_ttl() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let cache = TreeCache::new(); // 50 ms TTL; the whole test runs inside it

    let before = cache.get_or_try_fetch(counting_fetch(&CALLS)).unwrap();
    assert_eq!(CALLS.load(Ordering::Relaxed), 1);

    // Duplicate call inside the TTL collapses into a hit — no walk.
    let _ = cache.get_or_try_fetch(counting_fetch(&CALLS)).unwrap();
    assert_eq!(CALLS.load(Ordering::Relaxed), 1, "within TTL this is a hit");

    // The action layer invalidates: the very next call must walk again,
    // even though the TTL has not elapsed.
    let new_revision = cache.invalidate();
    let after = cache.get_or_try_fetch(counting_fetch(&CALLS)).unwrap();
    assert_eq!(
        CALLS.load(Ordering::Relaxed),
        2,
        "invalidate must defeat the TTL"
    );
    assert!(after.revision > before.revision);
    assert!(new_revision <= after.revision);
    assert!(!cache.is_current(before.revision));
}

/// R11.4: The TTL is short (~50 ms) and is a fallback, not the refresh mechanism.
#[test]
fn r11_4_ttl_is_short_fallback_not_refresh_mechanism() {
    // The default is the documented short window.
    assert_eq!(DEFAULT_TTL, Duration::from_millis(50));

    // Even with a generous TTL, explicit invalidation drives the refresh —
    // the TTL is never load-bearing for correctness.
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let cache = TreeCache::with_ttl(Duration::from_secs(3600));
    let _ = cache.get_or_try_fetch(counting_fetch(&CALLS)).unwrap();
    let _ = cache.get_or_try_fetch(counting_fetch(&CALLS)).unwrap();
    assert_eq!(CALLS.load(Ordering::Relaxed), 1, "TTL collapses duplicates");

    cache.invalidate();
    let _ = cache.get_or_try_fetch(counting_fetch(&CALLS)).unwrap();
    assert_eq!(
        CALLS.load(Ordering::Relaxed),
        2,
        "action-driven invalidation, not TTL expiry, triggers the walk"
    );

    // And the TTL does eventually expire on its own — it is a real fallback.
    static EXPIRING_CALLS: AtomicUsize = AtomicUsize::new(0);
    let short = TreeCache::with_ttl(Duration::from_millis(10));
    let _ = short
        .get_or_try_fetch(counting_fetch(&EXPIRING_CALLS))
        .unwrap();
    std::thread::sleep(Duration::from_millis(60));
    let _ = short
        .get_or_try_fetch(counting_fetch(&EXPIRING_CALLS))
        .unwrap();
    assert_eq!(
        EXPIRING_CALLS.load(Ordering::Relaxed),
        2,
        "expired entry falls back to a fresh walk"
    );
}

/// R11.5: Errors are never cached. A failure is not a result.
#[test]
fn r11_5_errors_are_never_cached() {
    let cache = TreeCache::new();
    let revision_before = cache.revision();

    // A failed walk propagates as a typed error, not an empty result.
    let failed = cache.get_or_try_fetch(|| Err::<UITreeNode, _>("BackendUnavailable"));
    assert_eq!(failed, Err("BackendUnavailable"));

    // The failure changed nothing: no entry, no revision bump.
    assert_eq!(
        cache.revision(),
        revision_before,
        "a failed walk must not bump the revision"
    );

    // The very next call walks again and succeeds — the failure did not
    // occupy the cache for the duration of the TTL.
    let ok = cache
        .get_or_try_fetch(|| Ok::<_, ()>(sample_tree()))
        .unwrap();
    assert_eq!(
        ok.revision,
        revision_before + 1,
        "success stamps the (bumped) revision into the payload"
    );
    assert_eq!(revision_before + 1, cache.revision());
}
