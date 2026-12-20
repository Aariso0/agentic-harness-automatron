//! Node representations and the `AddressableNode` trait matching `docs/api/schema.md`.
//!
//! Provides [`NodeState`], [`AddressableNode`], [`TreeNode`], [`WireNode`],
//! [`WalkReport`], and [`UITreeNode`].

use super::address::NodeId;
use super::coords::{CoordSpace, Rect};
use crate::normalize::Role;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct NodeState {
    #[serde(rename = "e")]
    pub enabled: Option<bool>,

    #[serde(rename = "f")]
    pub focused: Option<bool>,

    #[serde(rename = "c")]
    pub checked: Option<bool>,

    #[serde(rename = "sel")]
    pub selected: Option<bool>,

    #[serde(rename = "exp")]
    pub expanded: Option<bool>,
}

impl NodeState {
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

pub trait AddressableNode {
    fn role(&self) -> Role;

    fn name(&self) -> Option<&str>;

    fn bounds(&self) -> Option<Rect>;

    fn state(&self) -> NodeState;

    fn child_count(&self) -> usize;

    fn get_child(&self, index: usize) -> Option<&dyn AddressableNode>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct TreeNode {
    pub id: Option<NodeId>,
    pub role: Role,
    pub name: Option<String>,
    pub bounds: Option<Rect>,
    pub state: NodeState,
    pub children: Vec<TreeNode>,
    pub visible: bool,
    pub untrusted: bool,
}

impl TreeNode {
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

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct WireNode {
    #[serde(rename = "i")]
    pub id: NodeId,

    #[serde(rename = "r")]
    pub role: Role,

    #[serde(rename = "n")]
    pub name: Option<String>,

    #[serde(rename = "b")]
    pub bounds: Option<Rect>,

    #[serde(rename = "s")]
    pub state: NodeState,

    #[serde(rename = "k")]
    pub children: Vec<NodeId>,

    #[serde(rename = "v")]
    pub visible: bool,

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

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct WalkReport {
    pub visited: usize,
    pub emitted: usize,
    pub pruned: usize,
    #[serde(default)]
    pub skipped: usize,
    #[serde(default)]
    pub collapsed: usize,
    pub truncated: bool,
    pub cutoff: Option<String>,
    pub elapsed_ms: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct UITreeNode {
    pub revision: u64,
    pub root: NodeId,
    pub coord: CoordSpace,
    pub nodes: Vec<WireNode>,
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
