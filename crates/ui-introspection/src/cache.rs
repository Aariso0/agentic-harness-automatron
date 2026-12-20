//! Revision-stamped freshness window — the **cache-manager** module.
//!
//! Guards against repeated expensive tree walks with a short-lived cache and
//! makes staleness *detectable* rather than silent. See `docs/adr/README.md` D8,
//! `docs/requirements.md` R11, and `docs/api/protocol.md` §`invalidate` / §7.
//!
//! Three rules this module exists to enforce:
//!
//! 1. **Errors are never cached.** A failure is an event, not a state. Only a
//!    successful snapshot is stored (R11.5).
//! 2. **TTL is a fallback, not the refresh mechanism.** The input layer calls
//!    [`TreeCache::invalidate`] after every action; the ~50 ms window exists
//!    only to collapse duplicate calls inside one action (R11.4).
//! 3. **Every snapshot carries a monotonic `revision`.** A caller can always
//!    tell whether what it holds is current (R11.1, R11.2).
//!
//! The cache does **not** perform the tree walk itself — the walk is injected
//! as a closure so this module has no dependency on `tree-walker`, and a
//! failing walk propagates out untouched.
//!
//! Std-only: `RwLock`, `AtomicU64`, `Instant`, `Duration`. No I/O, no new
//! dependencies (D9).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, Instant};

use crate::tree::UITreeNode;

pub const DEFAULT_TTL: Duration = Duration::from_millis(50);

struct Entry {
    tree: Arc<UITreeNode>,
    stored_at: Instant,
}

impl Entry {
    fn is_fresh(&self, ttl: Duration) -> bool {
        self.stored_at.elapsed() < ttl
    }
}

pub struct TreeCache {
    inner: RwLock<Option<Entry>>,
    revision: AtomicU64,
    ttl: Duration,
}

impl Default for TreeCache {
    fn default() -> Self {
        Self::new()
    }
}

impl TreeCache {
    pub fn new() -> Self {
        Self::with_ttl(DEFAULT_TTL)
    }

    pub fn with_ttl(ttl: Duration) -> Self {
        Self {
            inner: RwLock::new(None),
            revision: AtomicU64::new(0),
            ttl,
        }
    }

    pub fn get_or_try_fetch<F, E>(&self, fetch: F) -> Result<Arc<UITreeNode>, E>
    where
        F: FnOnce() -> Result<UITreeNode, E>,
    {
        if let Some(hit) = self.fresh_hit() {
            return Ok(hit);
        }

        let mut tree = fetch()?;

        let mut guard = self.write();
        let revision = self.revision.fetch_add(1, Ordering::AcqRel) + 1;
        tree.revision = revision;
        let tree = Arc::new(tree);
        *guard = Some(Entry {
            tree: Arc::clone(&tree),
            stored_at: Instant::now(),
        });
        drop(guard);

        Ok(tree)
    }

    pub fn invalidate(&self) -> u64 {
        let mut guard = self.write();
        let revision = self.revision.fetch_add(1, Ordering::AcqRel) + 1;
        *guard = None;
        revision
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    pub fn tick(&self) -> u64 {
        self.revision.fetch_add(1, Ordering::AcqRel) + 1
    }

    pub fn is_current(&self, held: u64) -> bool {
        held == self.revision()
    }

    pub fn ttl(&self) -> Duration {
        self.ttl
    }

    fn fresh_hit(&self) -> Option<Arc<UITreeNode>> {
        let guard = self.read();
        guard
            .as_ref()
            .filter(|entry| entry.is_fresh(self.ttl))
            .map(|entry| Arc::clone(&entry.tree))
    }

    fn read(&self) -> RwLockReadGuard<'_, Option<Entry>> {
        self.inner.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, Option<Entry>> {
        self.inner.write().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::normalize::Role;
    use crate::tree::{CoordSpace, DisplayRect, NodeId, Origin, Rect, WalkReport, WireNode};
    use std::sync::atomic::AtomicUsize;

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
                name: Some("Test Window".to_string()),
                bounds: Some(Rect::new(0.0, 0.0, 800.0, 600.0)),
                state: Default::default(),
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

    #[test]
    fn miss_then_hit_within_ttl() {
        let cache = TreeCache::new();
        let calls = AtomicUsize::new(0);
        let fetch = || {
            calls.fetch_add(1, Ordering::Relaxed);
            Ok::<_, ()>(sample_tree())
        };

        let first = cache.get_or_try_fetch(fetch).unwrap();
        let second = cache.get_or_try_fetch(fetch).unwrap();

        assert_eq!(calls.load(Ordering::Relaxed), 1, "second call must hit");
        assert!(Arc::ptr_eq(&first, &second), "hit returns same snapshot");
    }

    #[test]
    fn zero_ttl_always_walks() {
        let cache = TreeCache::with_ttl(Duration::ZERO);
        let calls = AtomicUsize::new(0);
        let fetch = || {
            calls.fetch_add(1, Ordering::Relaxed);
            Ok::<_, ()>(sample_tree())
        };

        let _ = cache.get_or_try_fetch(fetch).unwrap();
        let _ = cache.get_or_try_fetch(fetch).unwrap();

        assert_eq!(calls.load(Ordering::Relaxed), 2, "zero TTL never retains");
    }

    #[test]
    fn expired_entry_is_refetched() {
        let cache = TreeCache::with_ttl(Duration::from_millis(10));
        let calls = AtomicUsize::new(0);
        let fetch = || {
            calls.fetch_add(1, Ordering::Relaxed);
            Ok::<_, ()>(sample_tree())
        };

        let _ = cache.get_or_try_fetch(fetch).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        let _ = cache.get_or_try_fetch(fetch).unwrap();

        assert_eq!(calls.load(Ordering::Relaxed), 2, "expired entry is a miss");
    }

    #[test]
    fn invalidate_forces_fresh_walk_inside_ttl() {
        let cache = TreeCache::new();
        let calls = AtomicUsize::new(0);
        let fetch = || {
            calls.fetch_add(1, Ordering::Relaxed);
            Ok::<_, ()>(sample_tree())
        };

        let before = cache.get_or_try_fetch(fetch).unwrap();
        let revision_before = cache.revision();

        let new_revision = cache.invalidate();
        assert!(new_revision > revision_before, "invalidate bumps revision");
        assert!(
            !cache.is_current(before.revision),
            "held snapshot now stale"
        );

        let _ = cache.get_or_try_fetch(fetch).unwrap();
        assert_eq!(
            calls.load(Ordering::Relaxed),
            2,
            "invalidate must defeat the TTL"
        );
    }

    #[test]
    fn errors_are_never_cached() {
        let cache = TreeCache::new();
        let revision_before = cache.revision();

        let result = cache.get_or_try_fetch(|| Err("backend unavailable"));
        assert_eq!(result, Err("backend unavailable"));
        assert_eq!(
            cache.revision(),
            revision_before,
            "a failed walk must not bump the revision"
        );

        let ok = cache
            .get_or_try_fetch(|| Ok::<_, ()>(sample_tree()))
            .unwrap();
        assert_eq!(ok.revision, revision_before + 1, "success stamps revision");
    }

    #[test]
    fn revision_is_monotonic_and_stamped_into_payload() {
        let cache = TreeCache::with_ttl(Duration::ZERO);

        let mut previous = cache.revision();
        for _ in 0..5 {
            let tree = cache
                .get_or_try_fetch(|| Ok::<_, ()>(sample_tree()))
                .unwrap();
            let current = cache.revision();
            assert!(current > previous, "revision must strictly increase");
            assert_eq!(
                tree.revision, current,
                "payload revision and counter must agree"
            );
            previous = current;
        }
    }

    #[test]
    fn caller_detects_currency_after_invalidate_and_refresh() {
        let cache = TreeCache::new();

        let held = cache
            .get_or_try_fetch(|| Ok::<_, ()>(sample_tree()))
            .unwrap();
        assert!(
            cache.is_current(held.revision),
            "freshly fetched snapshot is current"
        );

        cache.invalidate();
        assert!(
            !cache.is_current(held.revision),
            "invalidation makes the held snapshot detectably stale"
        );

        let fresh = cache
            .get_or_try_fetch(|| Ok::<_, ()>(sample_tree()))
            .unwrap();
        assert!(cache.is_current(fresh.revision));
        assert!(
            !cache.is_current(held.revision),
            "old snapshot stays stale after a newer walk"
        );
    }

    #[test]
    fn concurrent_readers_share_one_snapshot() {
        let cache = Arc::new(TreeCache::new());
        let _ = cache
            .get_or_try_fetch(|| Ok::<_, ()>(sample_tree()))
            .unwrap();

        let handles: Vec<_> = (0..8)
            .map(|_| {
                let cache = Arc::clone(&cache);
                std::thread::spawn(move || {
                    cache
                        .get_or_try_fetch(|| Ok::<_, ()>(sample_tree()))
                        .unwrap()
                })
            })
            .collect();

        let first = cache
            .get_or_try_fetch(|| Ok::<_, ()>(sample_tree()))
            .unwrap();
        for handle in handles {
            let got = handle.join().unwrap();
            assert!(
                Arc::ptr_eq(&first, &got),
                "concurrent readers within TTL share one snapshot"
            );
        }
    }
}
