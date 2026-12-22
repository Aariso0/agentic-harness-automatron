//! Deterministic candidate enumeration capped at 32 items.

use crate::score::{is_actionable_role, score_node, tokenize_task};
use serde::{Deserialize, Serialize};
use ui_introspection::{CoordSpace, Rect, Role, UITreeNode};
use virtual_input::SessionTarget;

/// Hard upper bound on returned candidates (`modules/ui-action.md`).
pub const MAX_CANDIDATES: usize = 32;

/// One candidate node offered to the grounder/planner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionCandidate {
    /// Stable node identifier from the snapshot.
    pub node_id: String,
    /// Normalized accessibility role.
    pub role: Role,
    /// Accessible name.
    pub name: String,
    /// Bounding rectangle in `coord_space`.
    pub bounds: Rect,
    /// Deterministic feature score (overlap + focus + role).
    pub score: u32,
}

/// Shortlist returned by `ui.candidates`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CandidateList {
    /// Target seat this shortlist applies to.
    pub session: SessionTarget,
    /// Snapshot revision that produced these candidates.
    pub revision: u64,
    /// Coordinate space of the snapshot bounds.
    pub coord_space: CoordSpace,
    /// At most [`MAX_CANDIDATES`] (32) deterministic candidates.
    pub candidates: Vec<ActionCandidate>,
}

/// Walks `tree` deterministically and returns up to `limit.min(MAX_CANDIDATES)`
/// actionable candidates.
///
/// Filtering rules (`modules/ui-action.md`):
/// - Actionable role
/// - Visible (`v == true`)
/// - Enabled (not explicitly `Some(false)`)
/// - Non-degenerate on-screen bounds
/// - Non-empty accessible name
pub fn enumerate_candidates(
    tree: &UITreeNode,
    task: &str,
    session: SessionTarget,
    limit: usize,
) -> CandidateList {
    let cap = limit.min(MAX_CANDIDATES);
    let tokens = tokenize_task(task);

    let mut out = Vec::new();
    for node in &tree.nodes {
        if !is_actionable_role(node.role) {
            continue;
        }
        if !node.visible {
            continue;
        }
        if node.state.enabled == Some(false) {
            continue;
        }
        let Some(bounds) = node.bounds else {
            continue;
        };
        if bounds.is_degenerate() {
            continue;
        }
        let Some(name) = node.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) else {
            continue;
        };

        let score = score_node(node, &tokens);
        out.push(ActionCandidate {
            node_id: node.id.to_string(),
            role: node.role,
            name: name.to_string(),
            bounds,
            score,
        });
    }

    // Deterministic sort: highest score first, tie-break by node_id ascending.
    out.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.node_id.cmp(&b.node_id)));
    out.truncate(cap);

    CandidateList {
        session,
        revision: tree.revision,
        coord_space: tree.coord,
        candidates: out,
    }
}
