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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreeBudget {
    pub max_nodes: usize,
    pub max_depth: usize,
    pub deadline: Duration,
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

#[derive(Debug, Clone)]
pub struct WalkItem<N> {
    pub node: N,
    pub parent: Option<String>,
    pub depth: usize,
}

#[derive(Debug, Clone)]
pub struct SkippedNode {
    pub id: String,
    pub depth: usize,
}

#[derive(Debug, Clone)]
pub enum WalkEvent<N> {
    Node(WalkItem<N>),
    Skipped(SkippedNode),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WalkStats {
    pub visited: usize,
    pub emitted: usize,
    pub skipped: usize,
    pub pruned: usize,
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
        assert!(names.iter().any(|n| n == "Demo Window"));
        assert!(!names.iter().any(|n| n == "Save"));
        assert_eq!(names.len(), 2);
    }

    #[test]
    fn stale_child_is_counted_not_silently_dropped() {
        let backend = FixtureBackend::new("root");
        let mut root = FixtureNode::new("root", "application", None, None);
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
