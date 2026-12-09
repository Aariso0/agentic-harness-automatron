//! Node representations within the arena.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct ArenaNode<T> {
    pub id: usize,

    pub parent: Option<usize>,

    pub children: Vec<usize>,

    pub data: T,
}

impl<T> ArenaNode<T> {
    pub fn new(id: usize, parent: Option<usize>, data: T) -> Self {
        Self {
            id,
            parent,
            children: Vec::new(),
            data,
        }
    }

    pub fn data(&self) -> &T {
        &self.data
    }

    pub fn data_mut(&mut self) -> &mut T {
        &mut self.data
    }

    pub fn is_root(&self) -> bool {
        self.parent.is_none()
    }

    pub fn is_leaf(&self) -> bool {
        self.children.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct RawNode {
    pub id: String,

    pub role: String,

    pub name: Option<String>,

    pub bounds: Option<[f64; 4]>,

    pub enabled: Option<bool>,

    pub focused: Option<bool>,

    pub checked: Option<bool>,

    pub selected: Option<bool>,

    pub expanded: Option<bool>,

    pub visible: Option<bool>,
}

impl RawNode {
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
