//! Node identity synthesis and checkpoint verification matching `docs/schema.md` §6.
//!
//! Provides [`StructuralPath`], [`ContentHash`], [`NodeId`], and [`Addresser`].
//! All content hashing uses strictly the Rust standard library `DefaultHasher`.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::hash_map::DefaultHasher;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::str::FromStr;

use super::coords::Rect;
use super::node::{AddressableNode, NodeState, TreeNode};
use crate::normalize::Role;

/// Errors encountered while parsing addresses or node identifiers.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AddressError {
    #[error("empty node ID")]
    EmptyNodeId,
    #[error("empty structural path")]
    EmptyStructuralPath,
    #[error("invalid structural path '{0}'")]
    InvalidStructuralPath(String),
    #[error("invalid segment in structural path '{0}': {1}")]
    InvalidPathSegment(String, std::num::ParseIntError),
    #[error("invalid content hash format '{0}': {1}")]
    InvalidContentHash(String, std::num::ParseIntError),
    #[error("invalid node ID format: expected 'path' or 'path@hash', got '{0}'")]
    InvalidNodeIdFormat(String),
}

/// 0-indexed child indices from the tree root (e.g., `"0.3.1.7"`).
#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct StructuralPath {
    indices: Vec<usize>,
}

impl StructuralPath {
    /// Creates a structural path from a slice or vector of indices.
    pub fn new(indices: Vec<usize>) -> Self {
        Self { indices }
    }

    /// Returns the root structural path (`"0"`).
    pub fn root() -> Self {
        Self { indices: vec![0] }
    }

    /// Derives a child path at the given 0-based child index.
    pub fn child(&self, index: usize) -> Self {
        let mut child_indices = self.indices.clone();
        child_indices.push(index);
        Self {
            indices: child_indices,
        }
    }

    /// Returns the parent path, or `None` if this path has only a root segment or is empty.
    pub fn parent(&self) -> Option<Self> {
        if self.indices.len() <= 1 {
            None
        } else {
            let mut parent_indices = self.indices.clone();
            parent_indices.pop();
            Some(Self {
                indices: parent_indices,
            })
        }
    }

    /// Returns the depth in the tree (root is depth 0).
    pub fn depth(&self) -> usize {
        self.indices.len().saturating_sub(1)
    }

    /// Returns a slice over the structural path indices.
    pub fn indices(&self) -> &[usize] {
        &self.indices
    }

    /// Returns `true` if this is the root node path (`"0"`).
    pub fn is_root(&self) -> bool {
        self.indices.as_slice() == [0]
    }
}

impl fmt::Display for StructuralPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, idx) in self.indices.iter().enumerate() {
            if i > 0 {
                f.write_str(".")?;
            }
            write!(f, "{}", idx)?;
        }
        Ok(())
    }
}

impl FromStr for StructuralPath {
    type Err = AddressError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.is_empty() {
            return Err(AddressError::EmptyStructuralPath);
        }
        let mut indices = Vec::new();
        for seg in s.split('.') {
            if seg.is_empty() {
                return Err(AddressError::InvalidStructuralPath(s.to_owned()));
            }
            let idx = seg
                .parse::<usize>()
                .map_err(|e| AddressError::InvalidPathSegment(seg.to_owned(), e))?;
            indices.push(idx);
        }
        Ok(Self { indices })
    }
}

impl Serialize for StructuralPath {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for StructuralPath {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// Content hash computed via `DefaultHasher` over `(Role, Name, Bounds, State)`.
///
/// Distinguishes siblings at the same structural position after a mutation.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ContentHash(pub u64);

impl ContentHash {
    /// Computes the content hash from its constituent element attributes.
    pub fn compute(
        role: Role,
        name: Option<&str>,
        bounds: Option<Rect>,
        state: &NodeState,
    ) -> Self {
        let mut hasher = DefaultHasher::new();
        role.hash(&mut hasher);
        name.hash(&mut hasher);
        bounds.hash(&mut hasher);
        state.hash(&mut hasher);
        Self(hasher.finish())
    }

    /// Computes the content hash directly from an [`AddressableNode`].
    pub fn compute_from_node<N: AddressableNode + ?Sized>(node: &N) -> Self {
        Self::compute(node.role(), node.name(), node.bounds(), &node.state())
    }
}

impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

impl fmt::Debug for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ContentHash({:016x})", self.0)
    }
}

impl FromStr for ContentHash {
    type Err = AddressError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let val = u64::from_str_radix(s, 16)
            .map_err(|e| AddressError::InvalidContentHash(s.to_owned(), e))?;
        Ok(Self(val))
    }
}

impl Serialize for ContentHash {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for ContentHash {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// Synthesized node identifier matching `docs/schema.md` §6.
///
/// Formatted on the wire as `"path"` (e.g. `"0.3.1.7"`) or `"path@hash"`
/// (e.g. `"0.3.1.7@f9a2c1"`).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct NodeId {
    path: StructuralPath,
    content_hash: Option<ContentHash>,
}

impl NodeId {
    /// Creates a composite `NodeId`.
    pub fn new(path: StructuralPath, content_hash: Option<ContentHash>) -> Self {
        Self { path, content_hash }
    }

    /// Creates a `NodeId` with an attached content hash.
    pub fn with_hash(path: StructuralPath, content_hash: ContentHash) -> Self {
        Self {
            path,
            content_hash: Some(content_hash),
        }
    }

    /// Creates a path-only `NodeId`.
    pub fn path_only(path: StructuralPath) -> Self {
        Self {
            path,
            content_hash: None,
        }
    }

    /// Creates a root `NodeId` (`"0"`).
    pub fn root() -> Self {
        Self::path_only(StructuralPath::root())
    }

    /// Returns the structural path.
    pub fn path(&self) -> &StructuralPath {
        &self.path
    }

    /// Returns the content hash, if present.
    pub fn content_hash(&self) -> Option<ContentHash> {
        self.content_hash
    }

    /// Sets or replaces the content hash.
    pub fn with_content_hash(mut self, hash: ContentHash) -> Self {
        self.content_hash = Some(hash);
        self
    }
}

impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.content_hash {
            Some(hash) => write!(f, "{}@{}", self.path, hash),
            None => write!(f, "{}", self.path),
        }
    }
}

impl FromStr for NodeId {
    type Err = AddressError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.is_empty() {
            return Err(AddressError::EmptyNodeId);
        }

        if let Some((path_part, hash_part)) = s.split_once('@') {
            if path_part.is_empty() || hash_part.is_empty() {
                return Err(AddressError::InvalidNodeIdFormat(s.to_owned()));
            }
            let path = StructuralPath::from_str(path_part)?;
            let hash = ContentHash::from_str(hash_part)?;
            Ok(Self {
                path,
                content_hash: Some(hash),
            })
        } else {
            let path = StructuralPath::from_str(s)?;
            Ok(Self {
                path,
                content_hash: None,
            })
        }
    }
}

impl Serialize for NodeId {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for NodeId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// Verifies whether a live node matches an expected `NodeId` checkpoint.
///
/// If `expected` includes a content hash, computes the current content hash of `node`
/// and asserts that they match. Returns `true` if `expected` has no content hash.
pub fn verify_checkpoint(expected: &NodeId, node: &dyn AddressableNode) -> bool {
    match expected.content_hash() {
        Some(expected_hash) => {
            let live_hash = ContentHash::compute_from_node(node);
            expected_hash == live_hash
        }
        None => true,
    }
}

/// Pre-pruning address synthesis logic and checkpoint verification.
pub struct Addresser;

impl Addresser {
    /// Assigns a `NodeId` to an individual node at the specified path.
    pub fn assign_id(path: &StructuralPath, node: &dyn AddressableNode) -> NodeId {
        let hash = ContentHash::compute_from_node(node);
        NodeId::with_hash(path.clone(), hash)
    }

    /// Traverses an `AddressableNode` tree pre-pruning and returns all synthesized `(NodeId, StructuralPath)` pairs.
    pub fn synthesize(root: &dyn AddressableNode) -> Vec<(NodeId, StructuralPath)> {
        let mut results = Vec::new();
        let root_path = StructuralPath::root();
        Self::synthesize_recursive(root, &root_path, &mut results);
        results
    }

    fn synthesize_recursive(
        node: &dyn AddressableNode,
        path: &StructuralPath,
        out: &mut Vec<(NodeId, StructuralPath)>,
    ) {
        let hash = ContentHash::compute_from_node(node);
        let id = NodeId::with_hash(path.clone(), hash);
        out.push((id, path.clone()));

        for idx in 0..node.child_count() {
            if let Some(child) = node.get_child(idx) {
                let child_path = path.child(idx);
                Self::synthesize_recursive(child, &child_path, out);
            }
        }
    }

    /// Recursively traverses a mutable `TreeNode` hierarchy and assigns synthesized `NodeId`s pre-pruning.
    pub fn assign_ids_to_tree(root: &mut TreeNode) {
        let root_path = StructuralPath::root();
        Self::assign_ids_recursive(root, &root_path);
    }

    fn assign_ids_recursive(node: &mut TreeNode, path: &StructuralPath) {
        let hash = ContentHash::compute(node.role, node.name.as_deref(), node.bounds, &node.state);
        node.id = Some(NodeId::with_hash(path.clone(), hash));

        for (idx, child) in node.children.iter_mut().enumerate() {
            let child_path = path.child(idx);
            Self::assign_ids_recursive(child, &child_path);
        }
    }

    /// Verifies whether a live node matches an expected `NodeId` checkpoint.
    pub fn verify_checkpoint(expected: &NodeId, node: &dyn AddressableNode) -> bool {
        verify_checkpoint(expected, node)
    }

    /// Performs a targeted checkpoint verification in a tree by resolving the path
    /// from `root` and checking the target node.
    pub fn verify_checkpoint_in_tree(expected: &NodeId, root: &dyn AddressableNode) -> bool {
        let indices = expected.path().indices();
        if indices.is_empty() {
            return false;
        }

        // Structural paths start with root index 0
        if indices[0] != 0 {
            return false;
        }

        let mut curr: &dyn AddressableNode = root;
        for &child_idx in &indices[1..] {
            match curr.get_child(child_idx) {
                Some(next) => curr = next,
                None => return false,
            }
        }

        Self::verify_checkpoint(expected, curr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structural_path_parsing_and_formatting() {
        let path = StructuralPath::from_str("0.3.1.7").unwrap();
        assert_eq!(path.indices(), &[0, 3, 1, 7]);
        assert_eq!(path.to_string(), "0.3.1.7");
        assert_eq!(path.depth(), 3);

        let child = path.child(2);
        assert_eq!(child.to_string(), "0.3.1.7.2");
        assert_eq!(child.parent().unwrap(), path);
    }

    #[test]
    fn node_id_wire_format_with_and_without_hash() {
        let path = StructuralPath::from_str("0.3.1.7").unwrap();
        let node_id_simple = NodeId::path_only(path.clone());
        assert_eq!(node_id_simple.to_string(), "0.3.1.7");

        let hash = ContentHash(0xf9a2c1);
        let node_id_hashed = NodeId::with_hash(path, hash);
        assert_eq!(node_id_hashed.to_string(), "0.3.1.7@0000000000f9a2c1");

        // Parse short hex as well
        let parsed: NodeId = "0.3.1.7@f9a2c1".parse().unwrap();
        assert_eq!(parsed.content_hash(), Some(ContentHash(0xf9a2c1)));
        assert_eq!(parsed.path().to_string(), "0.3.1.7");
    }

    #[test]
    fn checkpoint_verification_detects_changes() {
        let state = NodeState {
            enabled: Some(true),
            ..NodeState::default()
        };

        let initial_node = TreeNode::new(
            Role::Button,
            Some("Save".to_string()),
            Some(Rect::new(100.0, 200.0, 80.0, 24.0)),
            state,
            vec![],
            true,
            false,
        );

        let initial_id =
            Addresser::assign_id(&StructuralPath::from_str("0.1").unwrap(), &initial_node);
        assert!(verify_checkpoint(&initial_id, &initial_node));

        // Mutate node name
        let mut mutated_node = initial_node.clone();
        mutated_node.name = Some("Cancel".to_string());
        assert!(!verify_checkpoint(&initial_id, &mutated_node));
    }
}
