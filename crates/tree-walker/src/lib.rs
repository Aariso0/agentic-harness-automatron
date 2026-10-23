//Purpose: Navigates the accessibility tree starting from a given root node.
//Architecture:
//  Non-Recursive DFS: Implements a Depth-First Search using the standard Rust Iterator trait.
//  Instead of function recursion (which risks stack overflows on deeply nested Linux UIs),
// it uses an explicit Vec<String> stack allocated on the heap.
//  Cycle Detection: Maintains a HashSet of visited node IDs.
// This prevents infinite loops if a buggy OS application accidentally links a child node back to its parent.
// Fault Tolerance: Uses if let Ok(...) to gracefully skip stale nodes that disappear from the live UI during traversal.

use backend_trait::UiBackend;
use std::collections::HashSet;

pub mod budget;

pub use budget::{BoundedWalker, Cutoff, SkippedNode, TreeBudget, WalkEvent, WalkItem, WalkStats};

/// A Depth-First Search (DFS) iterator over any UI backend.
pub struct DfsWalker<'a, B: UiBackend> {
    backend: &'a B,
    stack: Vec<String>,
    visited: HashSet<String>,
}

impl<'a, B: UiBackend> DfsWalker<'a, B> {
    /// Initializes the walker starting from a specific node ID (usually the root).
    pub fn new(backend: &'a B, start_node_id: String) -> Self {
        Self {
            backend,
            stack: vec![start_node_id],
            visited: HashSet::new(),
        }
    }
}

/// The Iterator implementation for DfsWalker.
/// It yields nodes of type B::Node as it traverses the tree depth-first.
impl<'a, B: UiBackend> Iterator for DfsWalker<'a, B> {
    type Item = B::Node;

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(current_id) = self.stack.pop() {
            // Skip nodes we've already visited to avoid cycles.
            if self.visited.contains(&current_id) {
                continue;
            }
            self.visited.insert(current_id.clone());

            // Try to fetch the node data. If it's stale, we skip it and continue.
            let node = match self.backend.get_node(&current_id) {
                Ok(n) => n,
                Err(_) => continue, // Node disappeared; skip and keep walking.
            };

            // Push children in reverse so they are yielded in original order.
            if let Ok(children) = self.backend.get_child_ids(&current_id) {
                for child_id in children.into_iter().rev() {
                    if !self.visited.contains(&child_id) {
                        self.stack.push(child_id);
                    }
                }
            }

            // A leaf yields the node after checking for children.
            return Some(node);
        }
        None
    }
}
