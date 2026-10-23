//! Bounded, cycle-safe traversal.
//!
//! `DfsWalker` remains the unbounded reference iterator. `BoundedWalker` is the
//! production path: every walk carries a [`TreeBudget`], every node that cannot
//! be read is counted rather than silently dropped (R5.2), and the caller gets a
//! [`WalkStats`] report explaining why the walk stopped (R4.4).
//!
//! This module owns the *bound* and the traversal bookkeeping. The finalizer
//! owns the policy (what to do with the resulting tree) and passes an explicit
//! budget in.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use backend_trait::{UiBackend, UiNode};

/// A hard bound on one walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreeBudget {
    /// Maximum number of nodes emitted.
    pub max_nodes: usize,
    /// Maximum depth from the start node (start = 0).
    pub max_depth: usize,
    /// Wall-clock deadline measured from the start of the walk.
    pub deadline: Duration,
    /// How many nodes with degenerate (zero/negative-area) bounds may still be
    /// emitted. The default `0` drops them.
    pub max_off_screen: usize,
}

impl Default for TreeBudget {
    fn default() -> Self {
        Self {
            max_nodes: 10_000,
            max_depth: 64,
            deadline: Duration::from_secs(2),
            max_off_screen: 0,
        }
    }
}

impl TreeBudget {
    /// Rejects budgets that cannot describe a useful walk.
    pub fn validate(&self) -> Result<(), String> {
        if self.max_nodes == 0 {
            return Err("max_nodes must be greater than zero".to_string());
        }
        if self.deadline.is_zero() {
            return Err("deadline must be greater than zero".to_string());
        }
        Ok(())
    }
}

/// Why a walk stopped early.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cutoff {
    MaxNodes,
    MaxDepth,
    Deadline,
}

impl Cutoff {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::MaxNodes => "max_nodes",
            Self::MaxDepth => "max_depth",
            Self::Deadline => "deadline",
        }
    }
}

/// One successfully read node plus its position in the walk.
#[derive(Debug, Clone)]
pub struct WalkItem<N> {
    pub node: N,
    /// Backend id of the nearest emitted ancestor, if any.
    pub parent: Option<String>,
    pub depth: usize,
}

/// A read failure that the walk counted and moved past.
#[derive(Debug, Clone)]
pub struct SkippedNode {
    pub id: String,
    pub depth: usize,
}

/// One step of a bounded walk.
#[derive(Debug, Clone)]
pub enum WalkEvent<N> {
    Node(WalkItem<N>),
    Skipped(SkippedNode),
}

/// Counters describing a completed (or cut-off) walk.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WalkStats {
    pub visited: usize,
    pub emitted: usize,
    /// Nodes that could not be read and were counted rather than dropped.
    pub skipped: usize,
    /// Nodes removed by the pruner (or by the off-screen policy).
    pub pruned: usize,
    /// Collapsed containers whose children were deliberately not walked.
    pub collapsed: usize,
    pub truncated: bool,
    pub cutoff: Option<Cutoff>,
    pub elapsed_ms: u64,
}

struct Frame {
    id: String,
    parent: Option<String>,
    depth: usize,
}

/// A bounded DFS iterator. Yields [`WalkEvent`]s, including counted failures.
pub struct BoundedWalker<'a, B: UiBackend> {
    backend: &'a B,
    stack: Vec<Frame>,
    visited: HashSet<String>,
    budget: TreeBudget,
    include_collapsed: bool,
    start: Instant,
    stats: WalkStats,
    off_screen_emitted: usize,
    done: bool,
}

impl<'a, B: UiBackend> BoundedWalker<'a, B> {
    pub fn new(
        backend: &'a B,
        start_node_id: impl Into<String>,
        include_collapsed: bool,
        budget: TreeBudget,
    ) -> Self {
        Self {
            backend,
            stack: vec![Frame {
                id: start_node_id.into(),
                parent: None,
                depth: 0,
            }],
            visited: HashSet::new(),
            budget,
            include_collapsed,
            start: Instant::now(),
            stats: WalkStats::default(),
            off_screen_emitted: 0,
            done: false,
        }
    }

    /// The counters so far. Elapsed time is computed at call time.
    pub fn stats(&self) -> WalkStats {
        let mut stats = self.stats.clone();
        stats.elapsed_ms = self.start.elapsed().as_millis() as u64;
        stats
    }

    fn set_cutoff(&mut self, cutoff: Cutoff) {
        self.stats.truncated = true;
        self.stats.cutoff = Some(cutoff);
    }

    fn push_children(&mut self, ids: Vec<String>, parent: Option<&str>, depth: usize) {
        // Reverse so the stack pops in original child order.
        for id in ids.into_iter().rev() {
            self.stack.push(Frame {
                id,
                parent: parent.map(str::to_owned),
                depth,
            });
        }
    }
}

impl<B: UiBackend> Iterator for BoundedWalker<'_, B> {
    type Item = WalkEvent<B::Node>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }

        loop {
            if self.start.elapsed() >= self.budget.deadline {
                self.set_cutoff(Cutoff::Deadline);
                self.done = true;
                return None;
            }

            let frame = match self.stack.pop() {
                Some(frame) => frame,
                None => {
                    self.done = true;
                    return None;
                }
            };

            // Cycle detection / duplicate edge: visit each backend id once.
            if !self.visited.insert(frame.id.clone()) {
                continue;
            }
            self.stats.visited += 1;

            if frame.depth > self.budget.max_depth {
                self.set_cutoff(Cutoff::MaxDepth);
                self.stats.pruned += 1;
                continue;
            }

            let node = match self.backend.get_node(&frame.id) {
                Ok(node) => node,
                Err(_) => {
                    self.stats.skipped += 1;
                    return Some(WalkEvent::Skipped(SkippedNode {
                        id: frame.id,
                        depth: frame.depth,
                    }));
                }
            };

            // Degenerate bounds are screen geometry noise. The policy is an
            // explicit allowance, not a silent drop: `max_off_screen` nodes may
            // survive, the rest are counted as pruned and hoisted.
            let degenerate = node
                .bounds()
                .map(|b| b[2] <= 0.0 || b[3] <= 0.0)
                .unwrap_or(false);
            if degenerate {
                if self.off_screen_emitted >= self.budget.max_off_screen {
                    self.stats.pruned += 1;
                    match self.backend.get_child_ids(&frame.id) {
                        Ok(ids) => {
                            self.push_children(ids, frame.parent.as_deref(), frame.depth + 1)
                        }
                        Err(_) => self.stats.skipped += 1,
                    }
                    continue;
                }
                self.off_screen_emitted += 1;
            }

            if self.stats.emitted >= self.budget.max_nodes {
                self.set_cutoff(Cutoff::MaxNodes);
                self.done = true;
                return None;
            }

            // A collapsed container is emitted, but its children are not walked.
            // The event count keeps this visible in the report instead of
            // pretending the subtree was empty.
            let collapsed = !self.include_collapsed && node.expanded() == Some(false);
            let child_ids = if collapsed {
                self.stats.collapsed += 1;
                Vec::new()
            } else {
                match self.backend.get_child_ids(&frame.id) {
                    Ok(ids) => ids,
                    Err(_) => {
                        self.stats.skipped += 1;
                        Vec::new()
                    }
                }
            };

            self.stats.emitted += 1;
            let id = node.id();
            self.push_children(child_ids, Some(id.as_str()), frame.depth + 1);

            return Some(WalkEvent::Node(WalkItem {
                node,
                parent: frame.parent,
                depth: frame.depth,
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use backend_fixture::{demo_tree, FixtureBackend, FixtureNode, Rect};

    #[test]
    fn default_budget_is_bounded() {
        let budget = TreeBudget::default();
        assert!(budget.validate().is_ok());
        assert!(budget.max_nodes > 0);
        assert!(budget.max_depth > 0);
    }

    #[test]
    fn zero_budget_is_rejected() {
        let budget = TreeBudget {
            max_nodes: 0,
            ..TreeBudget::default()
        };
        assert!(budget.validate().is_err());
    }

    #[test]
    fn walk_emits_nodes_and_counts_collapsed_subtrees() {
        let backend = demo_tree();
        let mut walker = BoundedWalker::new(&backend, "root", false, TreeBudget::default());
        let mut names = Vec::new();
        for event in walker.by_ref() {
            if let WalkEvent::Node(item) = event {
                names.push(item.node.name().unwrap_or_default());
            }
        }
        // The collapsed "Files" container is emitted; "report.txt" is not.
        assert!(names.iter().any(|n| n == "Files"));
        assert!(!names.iter().any(|n| n == "report.txt"));
        assert_eq!(walker.stats().collapsed, 1);
    }

    #[test]
    fn max_depth_truncates_without_dropping_shallow_siblings() {
        let backend = demo_tree();
        let budget = TreeBudget {
            max_depth: 1,
            ..TreeBudget::default()
        };
        let walker = BoundedWalker::new(&backend, "root", true, budget);
        let mut names = Vec::new();
        for event in walker {
            if let WalkEvent::Node(item) = event {
                names.push(item.node.name().unwrap_or_default());
            }
        }
        // Depth 0 = root, depth 1 = window. The window's children are at depth
        // 2 and are cut, but the walk itself completes.
        assert!(names.iter().any(|n| n == "Demo Window"));
        assert!(!names.iter().any(|n| n == "Save"));
        assert_eq!(names.len(), 2);
    }

    #[test]
    fn stale_child_is_counted_not_silently_dropped() {
        let backend = FixtureBackend::new("root");
        let mut root = FixtureNode::new("root", "application", None, None);
        // Register a child id that does not exist.
        root.add_child(FixtureNode::new("ghost", "button", None, None));
        backend.add_node(std::sync::Arc::new(std::sync::RwLock::new(root)));

        let walker = BoundedWalker::new(&backend, "root", true, TreeBudget::default());
        let mut skipped = 0;
        for event in walker {
            if matches!(event, WalkEvent::Skipped(_)) {
                skipped += 1;
            }
        }
        assert_eq!(skipped, 1);
    }

    #[test]
    fn degenerate_bounds_are_pruned_by_default() {
        let backend = demo_tree();
        let walker = BoundedWalker::new(&backend, "root", true, TreeBudget::default());
        let mut saw_offscreen = false;
        for event in walker {
            if let WalkEvent::Node(item) = event {
                saw_offscreen |= item.node.id() == "offscreen";
            }
        }
        assert!(!saw_offscreen);
    }

    #[test]
    fn offscreen_allowance_is_respected() {
        let backend = demo_tree();
        let budget = TreeBudget {
            max_off_screen: 1,
            ..TreeBudget::default()
        };
        let walker = BoundedWalker::new(&backend, "root", true, budget);
        let mut saw_offscreen = false;
        for event in walker {
            if let WalkEvent::Node(item) = event {
                saw_offscreen |= item.node.id() == "offscreen";
            }
        }
        assert!(saw_offscreen);
    }

    #[test]
    fn rect_helper_does_not_panic() {
        let r = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert_eq!(r.width, 10.0);
    }
}
