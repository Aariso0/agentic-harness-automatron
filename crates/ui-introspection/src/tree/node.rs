//! Node representations and the `AddressableNode` trait matching `docs/schema.md`.
//!
//! Provides [`NodeState`], [`AddressableNode`], [`TreeNode`], [`WireNode`],
//! [`WalkReport`], and [`UITreeNode`].

use super::address::NodeId;
use super::coords::{CoordSpace, Rect};
use crate::normalize::Role;
use serde::{Deserialize, Serialize};

/// Accessible element state matching `docs/schema.md` §4.
///
/// Every field is `null` or boolean; there is no default.
/// All five keys are always present on the wire.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct NodeState {
    /// Enabled flag (`"e"`). `None` means unreported by OS.
    #[serde(rename = "e")]
    pub enabled: Option<bool>,

    /// Focused flag (`"f"`). `None` means unreported by OS.
    #[serde(rename = "f")]
    pub focused: Option<bool>,

    /// Checked tri-state (`"c"`): checkbox, radio, switch.
    #[serde(rename = "c")]
    pub checked: Option<bool>,

    /// Selected flag (`"sel"`).
    #[serde(rename = "sel")]
    pub selected: Option<bool>,

    /// Expanded tri-state (`"exp"`): disclosure, tree, combo.
    #[serde(rename = "exp")]
    pub expanded: Option<bool>,
}

impl NodeState {
    /// Constructs a new `NodeState` with explicit values for all 5 flags.
    pub const fn new(
        enabled: Option<bool>,
        focused: Option<bool>,
        checked: Option<bool>,
        selected: Option<bool>,
        expanded: Option<bool>,
    ) -> Self {
        Self {
            enabled,
            focused,
            checked,
            selected,
            expanded,
        }
    }

    /// Constructs a state where all fields are unknown (`None`).
    pub const fn unknown() -> Self {
        Self {
            enabled: None,
            focused: None,
            checked: None,
            selected: None,
            expanded: None,
        }
    }
}

/// Common trait for any node capable of address synthesis and checkpoint verification.
pub trait AddressableNode {
    /// The normalized accessibility role.
    fn role(&self) -> Role;

    /// The accessible name, if reported.
    fn name(&self) -> Option<&str>;

    /// The bounding rectangle in canonical space, if reported.
    fn bounds(&self) -> Option<Rect>;

    /// The element state flags.
    fn state(&self) -> NodeState;

    /// The number of immediate children.
    fn child_count(&self) -> usize;

    /// Accesses an immediate child at the given 0-based index.
    fn get_child(&self, index: usize) -> Option<&dyn AddressableNode>;
}

/// An in-memory hierarchical tree node representation before wire serialization.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeNode {
    /// Synthesized node identifier (assigned pre-pruning).
    pub id: Option<NodeId>,
    /// Normalized role.
    pub role: Role,
    /// Accessible name.
    pub name: Option<String>,
    /// Bounding rectangle.
    pub bounds: Option<Rect>,
    /// Element state.
    pub state: NodeState,
    /// Subtree child nodes.
    pub children: Vec<TreeNode>,
    /// Whether this element is visible in the current screen state.
    pub visible: bool,
    /// Whether text-bearing fields contain untrusted third-party content.
    pub untrusted: bool,
}

impl TreeNode {
    /// Creates a new `TreeNode` without an ID.
    pub fn new(
        role: Role,
        name: Option<String>,
        bounds: Option<Rect>,
        state: NodeState,
        children: Vec<TreeNode>,
        visible: bool,
        untrusted: bool,
    ) -> Self {
        Self {
            id: None,
            role,
            name,
            bounds,
            state,
            children,
            visible,
            untrusted,
        }
    }
}

impl AddressableNode for TreeNode {
    fn role(&self) -> Role {
        self.role
    }

    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn bounds(&self) -> Option<Rect> {
        self.bounds
    }

    fn state(&self) -> NodeState {
        self.state
    }

    fn child_count(&self) -> usize {
        self.children.len()
    }

    fn get_child(&self, index: usize) -> Option<&dyn AddressableNode> {
        self.children.get(index).map(|c| c as &dyn AddressableNode)
    }
}

/// Wire node representation matching `docs/schema.md` §5.
///
/// Nodes are stored in a flat array and referenced by `NodeId`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct WireNode {
    /// Node identifier (`"i"`).
    #[serde(rename = "i")]
    pub id: NodeId,

    /// Normalized role (`"r"`).
    #[serde(rename = "r")]
    pub role: Role,

    /// Accessible name (`"n"`). `None` (`null`) != `""`.
    #[serde(rename = "n")]
    pub name: Option<String>,

    /// Canonical bounds `[x, y, w, h]` (`"b"`). `None` when unreported.
    #[serde(rename = "b")]
    pub bounds: Option<Rect>,

    /// Element state flags (`"s"`).
    #[serde(rename = "s")]
    pub state: NodeState,

    /// Child `NodeId` references (`"k"`).
    #[serde(rename = "k")]
    pub children: Vec<NodeId>,

    /// Visible in current screen state (`"v"`).
    #[serde(rename = "v")]
    pub visible: bool,

    /// Untrusted third-party content flag (`"u"`).
    #[serde(rename = "u")]
    pub untrusted: bool,
}

impl AddressableNode for WireNode {
    fn role(&self) -> Role {
        self.role
    }

    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn bounds(&self) -> Option<Rect> {
        self.bounds
    }

    fn state(&self) -> NodeState {
        self.state
    }

    fn child_count(&self) -> usize {
        0
    }

    fn get_child(&self, _index: usize) -> Option<&dyn AddressableNode> {
        None
    }
}

/// Diagnostic report accompanying a walk, matching `docs/schema.md` §8.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct WalkReport {
    /// Number of nodes visited.
    pub visited: usize,
    /// Number of nodes emitted in final payload.
    pub emitted: usize,
    /// Number of nodes pruned.
    pub pruned: usize,
    /// Nodes that could not be read and were counted rather than dropped (R5.2).
    #[serde(default)]
    pub skipped: usize,
    /// Collapsed containers whose children were deliberately not walked (R8.2).
    #[serde(default)]
    pub collapsed: usize,
    /// Whether walk was truncated due to budget/timeout.
    pub truncated: bool,
    /// Cutoff reason: `"max_nodes"`, `"max_depth"`, `"deadline"`, `"off_screen"`, or `None`.
    pub cutoff: Option<String>,
    /// Elapsed wall-clock time in milliseconds.
    pub elapsed_ms: u64,
}

/// Top-level wire schema payload matching `docs/schema.md` §9.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct UITreeNode {
    /// Monotonic revision counter.
    pub revision: u64,
    /// The root node's identifier.
    pub root: NodeId,
    /// Declared coordinate space for bounds.
    pub coord: CoordSpace,
    /// Flat array of id-addressed nodes.
    pub nodes: Vec<WireNode>,
    /// Walk diagnostic report.
    pub report: WalkReport,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_state_serde_all_keys_present() {
        let state = NodeState::new(Some(true), Some(false), None, None, Some(true));
        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(
            json,
            r#"{"e":true,"f":false,"c":null,"sel":null,"exp":true}"#
        );

        let deserialized: NodeState = serde_json::from_str(&json).unwrap();
        assert_eq!(state, deserialized);
    }
}
