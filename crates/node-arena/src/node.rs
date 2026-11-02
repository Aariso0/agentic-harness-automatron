//! Node representations within the arena.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// An entry in the flat arena holding user node payload along with structural indices.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ArenaNode<T> {
    /// Arena index (temporary sequential ID).
    pub id: usize,

    /// Index of parent node in the arena, or `None` if this is a root.
    pub parent: Option<usize>,

    /// Ordered indices of children in the arena.
    pub children: Vec<usize>,

    /// The payload stored in this node.
    pub data: T,
}

impl<T> ArenaNode<T> {
    /// Creates a new `ArenaNode`.
    pub fn new(id: usize, parent: Option<usize>, data: T) -> Self {
        Self {
            id,
            parent,
            children: Vec::new(),
            data,
        }
    }

    /// Returns a reference to the node payload.
    pub fn data(&self) -> &T {
        &self.data
    }

    /// Returns a mutable reference to the node payload.
    pub fn data_mut(&mut self) -> &mut T {
        &mut self.data
    }

    /// Checks if this node is a root (has no parent).
    pub fn is_root(&self) -> bool {
        self.parent.is_none()
    }

    /// Checks if this node is a leaf (has no children).
    pub fn is_leaf(&self) -> bool {
        self.children.is_empty()
    }
}

/// Unnormalized raw UI node representation extracted directly from an accessibility backend.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct RawNode {
    /// Platform-specific identifier or path (e.g. D-Bus path, AXUIElement handle, UIA RuntimeId).
    pub id: String,

    /// Raw platform-reported role string (e.g. "push button", "AXButton", "Button").
    pub role: String,

    /// Accessible name/label, if reported.
    pub name: Option<String>,

    /// Bounding rectangle `[x, y, width, height]` in screen space.
    pub bounds: Option<[f64; 4]>,

    /// Enabled interactive state flag.
    pub enabled: Option<bool>,

    /// Focused state flag.
    pub focused: Option<bool>,

    /// Checked state flag (checkbox, radio button, switch).
    pub checked: Option<bool>,

    /// Selected state flag.
    pub selected: Option<bool>,

    /// Expanded state flag (tree item, combo box, disclosure).
    pub expanded: Option<bool>,

    /// Visible-in-current-screen-state flag. `None` means unreported.
    pub visible: Option<bool>,
}

impl RawNode {
    /// Creates a new `RawNode` with basic role and ID.
    pub fn new(id: impl Into<String>, role: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            role: role.into(),
            name: None,
            bounds: None,
            enabled: None,
            focused: None,
            checked: None,
            selected: None,
            expanded: None,
            visible: None,
        }
    }
}
