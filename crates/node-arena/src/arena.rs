//! Contiguous arena storage and index-based tree management.

use std::collections::HashMap;
use thiserror::Error;

use crate::node::ArenaNode;

/// Errors that can occur when manipulating nodes within the arena.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ArenaError {
    #[error("Node index {0} out of bounds (len: {1})")]
    IndexOutOfBounds(usize, usize),

    #[error("Parent node index {0} not found")]
    ParentNotFound(usize),

    #[error("Child node index {0} not found")]
    ChildNotFound(usize),

    #[error("Cycle detected: node {0} cannot be an ancestor of itself")]
    CycleDetected(usize),
}

/// A contiguous, flat arena for storing hierarchical UI nodes.
#[derive(Debug, Clone)]
pub struct NodeArena<T> {
    nodes: Vec<ArenaNode<T>>,
    key_to_id: HashMap<String, usize>,
}

impl<T> Default for NodeArena<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> NodeArena<T> {
    /// Constructs a new, empty `NodeArena`.
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            key_to_id: HashMap::new(),
        }
    }

    /// Constructs an empty `NodeArena` with pre-allocated capacity for the node budget.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            nodes: Vec::with_capacity(capacity),
            key_to_id: HashMap::with_capacity(capacity),
        }
    }

    /// Number of nodes currently stored in the arena.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Checks if the arena is empty.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Returns the allocated capacity of the arena.
    pub fn capacity(&self) -> usize {
        self.nodes.capacity()
    }

    /// Clears the arena while preserving allocated buffer capacity for reuse across walks.
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.key_to_id.clear();
    }

    /// Allocates a new node in the arena with an associated unique external key (e.g. backend ID).
    ///
    /// If a `parent` index is provided, the new node's index is automatically appended to
    /// the parent's `children` list.
    pub fn alloc(
        &mut self,
        key: impl Into<String>,
        data: T,
        parent: Option<usize>,
    ) -> Result<usize, ArenaError> {
        let id = self.nodes.len();

        if let Some(parent_id) = parent {
            if parent_id >= id {
                return Err(ArenaError::ParentNotFound(parent_id));
            }
        }

        let k = key.into();
        self.key_to_id.insert(k, id);

        let node = ArenaNode::new(id, parent, data);
        self.nodes.push(node);

        if let Some(parent_id) = parent {
            self.nodes[parent_id].children.push(id);
        }

        Ok(id)
    }

    /// Allocates an anonymous node without an external key.
    pub fn alloc_anonymous(&mut self, data: T, parent: Option<usize>) -> Result<usize, ArenaError> {
        let id = self.nodes.len();

        if let Some(parent_id) = parent {
            if parent_id >= id {
                return Err(ArenaError::ParentNotFound(parent_id));
            }
        }

        let node = ArenaNode::new(id, parent, data);
        self.nodes.push(node);

        if let Some(parent_id) = parent {
            self.nodes[parent_id].children.push(id);
        }

        Ok(id)
    }

    /// Manually links a parent and child node by their arena indices.
    pub fn add_child(&mut self, parent_id: usize, child_id: usize) -> Result<(), ArenaError> {
        let total = self.nodes.len();
        if parent_id >= total {
            return Err(ArenaError::ParentNotFound(parent_id));
        }
        if child_id >= total {
            return Err(ArenaError::ChildNotFound(child_id));
        }

        // Cycle guard
        let mut curr = Some(parent_id);
        while let Some(ancestor) = curr {
            if ancestor == child_id {
                return Err(ArenaError::CycleDetected(child_id));
            }
            curr = self.nodes[ancestor].parent;
        }

        if !self.nodes[parent_id].children.contains(&child_id) {
            self.nodes[parent_id].children.push(child_id);
        }
        self.nodes[child_id].parent = Some(parent_id);

        Ok(())
    }

    /// Retrieves an immutable reference to the node at index `id`.
    pub fn get(&self, id: usize) -> Option<&ArenaNode<T>> {
        self.nodes.get(id)
    }

    /// Retrieves a mutable reference to the node at index `id`.
    pub fn get_mut(&mut self, id: usize) -> Option<&mut ArenaNode<T>> {
        self.nodes.get_mut(id)
    }

    /// Finds a node by its external string key.
    pub fn get_by_key(&self, key: &str) -> Option<&ArenaNode<T>> {
        let id = *self.key_to_id.get(key)?;
        self.nodes.get(id)
    }

    /// Looks up the arena index corresponding to an external string key.
    pub fn id_of_key(&self, key: &str) -> Option<usize> {
        self.key_to_id.get(key).copied()
    }

    /// Returns a slice of all stored arena nodes.
    pub fn nodes(&self) -> &[ArenaNode<T>] {
        &self.nodes
    }

    /// Returns the root node (first allocated node, index 0), if present.
    pub fn root(&self) -> Option<&ArenaNode<T>> {
        self.nodes.first()
    }

    /// Returns the immediate children indices of a node.
    pub fn children_of(&self, id: usize) -> Result<&[usize], ArenaError> {
        let node = self
            .nodes
            .get(id)
            .ok_or(ArenaError::IndexOutOfBounds(id, self.nodes.len()))?;
        Ok(&node.children)
    }

    /// Returns the parent index of a node, if it has one.
    pub fn parent_of(&self, id: usize) -> Result<Option<usize>, ArenaError> {
        let node = self
            .nodes
            .get(id)
            .ok_or(ArenaError::IndexOutOfBounds(id, self.nodes.len()))?;
        Ok(node.parent)
    }

    /// Iterator over references to all nodes in index order.
    pub fn iter(&self) -> impl Iterator<Item = &ArenaNode<T>> {
        self.nodes.iter()
    }

    /// Iterator over mutable references to all nodes in index order.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut ArenaNode<T>> {
        self.nodes.iter_mut()
    }

    /// Iterator traversing upwards through ancestors from `start_id`.
    pub fn ancestors(&self, start_id: usize) -> Ancestors<'_, T> {
        Ancestors {
            arena: self,
            current: self.nodes.get(start_id).and_then(|n| n.parent),
        }
    }

    /// Produces a pre-order depth-first search order of arena indices starting from `root_id`.
    pub fn dfs_preorder(&self, root_id: usize) -> Result<Vec<usize>, ArenaError> {
        if root_id >= self.nodes.len() {
            return Err(ArenaError::IndexOutOfBounds(root_id, self.nodes.len()));
        }

        let mut result = Vec::with_capacity(self.nodes.len());
        let mut stack = vec![root_id];

        while let Some(current) = stack.pop() {
            result.push(current);
            let children = &self.nodes[current].children;
            for &child_id in children.iter().rev() {
                stack.push(child_id);
            }
        }

        Ok(result)
    }

    /// Maps each payload in the arena using `f`, producing a new `NodeArena<U>`
    /// while preserving graph topology and index mappings.
    pub fn map<U, F>(&self, f: F) -> NodeArena<U>
    where
        F: Fn(&T) -> U,
    {
        let mut mapped_nodes = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            mapped_nodes.push(ArenaNode {
                id: node.id,
                parent: node.parent,
                children: node.children.clone(),
                data: f(&node.data),
            });
        }

        NodeArena {
            nodes: mapped_nodes,
            key_to_id: self.key_to_id.clone(),
        }
    }
}

/// An iterator over the ancestor indices of a node in the arena.
pub struct Ancestors<'a, T> {
    arena: &'a NodeArena<T>,
    current: Option<usize>,
}

impl<'a, T> Iterator for Ancestors<'a, T> {
    type Item = usize;

    fn next(&mut self) -> Option<Self::Item> {
        let curr_idx = self.current?;
        let node = self.arena.get(curr_idx)?;
        self.current = node.parent;
        Some(curr_idx)
    }
}
