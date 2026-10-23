//Purpose: Flattens the UI tree and aggressively filters out structural layout noise to save LLM context window tokens.
//Architecture:
//  Iterator Adapter Pattern: Takes ownership of the tree-walker iterator.
//  It intercepts nodes on the fly and silently drops useless UI elements (e.g., filler, unnamed panel, or frame).
//
//  Child Preservation: Because it sits after the walker in the pipeline,
//  dropping a parent layout node does not drop its actionable children.
//
//  Zero-Cost Abstraction: Does not allocate intermediate arrays; nodes stream directly through the filter.

use backend_trait::UiNode;

/// The single pruning rule, shared by the streaming adapter and the finalizer.
///
/// Keeping the predicate here means the finalizer never invents its own rule:
/// it only decides *when* to apply it and how to hoist children.
///
/// Geometry is deliberately **not** part of this predicate. Degenerate bounds
/// are an off-screen policy owned by the bounded walker, because that is where
/// the caller's explicit `max_off_screen` allowance lives.
pub fn should_keep(role: &str, name: Option<&str>) -> bool {
    let role = role.to_lowercase();

    // Structural junk.
    if role == "filler" || role == "unknown" {
        return false;
    }

    // Generic layout containers are noise unless they carry a real accessible
    // name (a named pane may be a sidebar or a landmark).
    let unnamed = name.map(|n| n.trim().is_empty()).unwrap_or(true);
    if unnamed
        && matches!(
            role.as_str(),
            "panel" | "frame" | "pane" | "group" | "generic"
        )
    {
        return false;
    }

    true
}

/// An iterator adapter that filters out useless layout nodes
/// to save LLM context window tokens.
pub struct TreePruner<I> {
    iter: I,
}

impl<I> TreePruner<I> {
    pub fn new(iter: I) -> Self {
        Self { iter }
    }
}

// We implement Iterator for TreePruner, but ONLY if the inner iterator (I)
// yields items (N) that implement our UiNode trait.
impl<I, N> Iterator for TreePruner<I>
where
    I: Iterator<Item = N>,
    N: UiNode,
{
    type Item = N;

    fn next(&mut self) -> Option<Self::Item> {
        // Keep pulling from the inner iterator (the walker) until we find a good node.
        self.iter
            .by_ref()
            .find(|node| should_keep(&node.role(), node.name().as_deref()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unnamed_containers_are_pruned() {
        assert!(!should_keep("panel", None));
        assert!(!should_keep("pane", Some("")));
        assert!(!should_keep("group", Some("   ")));
        assert!(!should_keep("generic", None));
    }

    #[test]
    fn named_containers_survive() {
        assert!(should_keep("pane", Some("Sidebar")));
        assert!(should_keep("group", Some("Filters")));
    }

    #[test]
    fn interactive_nodes_survive() {
        assert!(should_keep("button", None));
        assert!(should_keep("text_field", Some("Search")));
        assert!(should_keep("window", None));
    }

    #[test]
    fn filler_and_unknown_are_pruned() {
        assert!(!should_keep("filler", Some("anything")));
        assert!(!should_keep("unknown", Some("anything")));
    }
}
