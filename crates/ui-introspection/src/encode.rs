//! Minified JSON serialization of the spanning tree — the **encoder** module.
//!
//! Converts an addressed, pruned [`TreeNode`] hierarchy into the flat,
//! id-addressed wire payload ([`UITreeNode`]) and serializes it as minified
//! JSON. See `docs/requirements.md` § R14 and `docs/schema.md` for the normative
//! wire contract.
//!
//! # Why the wire shape is what it is (R14.2)
//!
//! Children are referenced by [`NodeId`], never inlined as nested subtrees:
//!
//! 1. **Size.** A pruned parent does not re-serialize its children, and no
//!    subtree is ever duplicated.
//! 2. **Diffability.** Diffing two snapshots becomes a set operation over ids
//!    rather than a tree comparison (R15.2).
//!
//! Short single-character keys (`i`, `r`, `n`, `b`, `s`, `k`, `v`, `u`) and the
//! absence of whitespace keep the payload close to its token cost in a caller's
//! context window (R14.1, R14.3).
//!
//! # What this module does NOT do
//!
//! - **No pruning or filtering.** That is the `pruner`'s job (R7.1); the encoder
//!   serializes whatever tree it is handed, unpruned trees included.
//! - **No transport.** Writing bytes to a socket belongs to
//!   `ui-introspection-server`. [`to_writer`] is the seam it will use.
//! - **No addressing.** Ids are synthesized by [`Addresser`](crate::Addresser)
//!   *before* this module runs (R6.1); [`encode_tree`] only reads them and
//!   reports a typed error when one is missing.
//!
//! # State emission
//!
//! `docs/schema.md` §4 is normative: **all five [`NodeState`](crate::NodeState)
//! keys are always present**, and absent-key-means-default is explicitly *not* a
//! rule. The encoder module blueprint once proposed omitting state fields that
//! equal a role default; that idea is superseded — it contradicts the schema and
//! R2.4's tri-state rule, where `None` and `Some(false)` are different facts.
//! See `docs/decisions.md` and the R14 conformance test.

use serde_json::Error as JsonError;
use thiserror::Error;

use crate::tree::node::TreeNode;
use crate::tree::{CoordSpace, NodeId, UITreeNode, WalkReport, WireNode};

/// Errors produced while encoding an addressed tree into the wire payload.
///
/// Per R5.1 a failure is a **typed error**, never an empty or partial result.
#[derive(Debug, Error)]
pub enum EncodeError {
    /// A node reached the encoder without a synthesized [`NodeId`].
    ///
    /// Addressing is a precondition (R6.1) and must run before encoding; this
    /// error means the caller skipped it rather than that the tree was empty.
    #[error("node has no synthesized NodeId; run Addresser::assign_ids_to_tree first")]
    MissingNodeId,

    /// The underlying `serde_json` serializer failed.
    #[error("failed to serialize UITreeNode: {0}")]
    Serialize(#[from] JsonError),
}

/// Converts an addressed [`TreeNode`] hierarchy into the flat wire payload.
///
/// `root` must already carry synthesized ids (see
/// [`Addresser::assign_ids_to_tree`](crate::Addresser::assign_ids_to_tree)); its
/// `children` are flattened into `nodes` and referenced by [`NodeId`]. Returns
/// [`EncodeError::MissingNodeId`] if any visited node is unaddressed.
///
/// `coord`, `revision`, and `report` are passed through verbatim — the encoder
/// never invents a coordinate space (R12.2) or a revision (R11.1).
pub fn encode_tree(
    root: &TreeNode,
    revision: u64,
    coord: CoordSpace,
    report: WalkReport,
) -> Result<UITreeNode, EncodeError> {
    let mut nodes = Vec::new();
    flatten(root, &mut nodes)?;

    Ok(UITreeNode {
        revision,
        root: root.id.clone().ok_or(EncodeError::MissingNodeId)?,
        coord,
        nodes,
        report,
    })
}

/// Serializes a wire payload to minified JSON (R14.1: no whitespace).
pub fn to_json(tree: &UITreeNode) -> Result<String, EncodeError> {
    Ok(serde_json::to_string(tree)?)
}

/// Serializes a wire payload as minified JSON to any writer.
///
/// This is the seam the IPC shell (`ui-introspection-server`) will use so it
/// never has to build an intermediate `String`.
pub fn to_writer<W: std::io::Write>(writer: W, tree: &UITreeNode) -> Result<(), EncodeError> {
    Ok(serde_json::to_writer(writer, tree)?)
}

/// Depth-first flatten: a node is emitted, then its children.
///
/// Order within `nodes` is not significant to the schema (references are by id),
/// but a stable, depth-first order keeps payloads diff-friendly (R15.2).
fn flatten(node: &TreeNode, out: &mut Vec<WireNode>) -> Result<(), EncodeError> {
    let id = node.id.clone().ok_or(EncodeError::MissingNodeId)?;

    let children: Vec<NodeId> = node
        .children
        .iter()
        .map(|child| child.id.clone().ok_or(EncodeError::MissingNodeId))
        .collect::<Result<_, _>>()?;

    out.push(WireNode {
        id,
        role: node.role,
        name: node.name.clone(),
        bounds: node.bounds,
        state: node.state,
        children,
        visible: node.visible,
        untrusted: node.untrusted,
    });

    for child in &node.children {
        flatten(child, out)?;
    }

    Ok(())
}
