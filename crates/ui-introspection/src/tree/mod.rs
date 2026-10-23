//! Spanning tree definitions, coordinate spaces, and address synthesis.

pub mod address;
pub mod coords;
pub mod node;

pub use address::{
    verify_checkpoint, AddressError, Addresser, ContentHash, NodeId, StructuralPath,
};
pub use coords::{CoordSpace, DisplayRect, Origin, Rect};
pub use node::{AddressableNode, NodeState, TreeNode, UITreeNode, WalkReport, WireNode};
