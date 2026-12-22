//! `ui-action` — turns perception into safe, named UI actions.
//!
//! Exposes two core operations:
//! - [`ActionService::candidates`] (`ui.candidates`): deterministically
//!   enumerates at most 32 actionable nodes from the current snapshot.
//! - [`ActionService::act`] (`ui.act`): validates the snapshot revision,
//!   re-resolves the target node, checks `enabled`, asks the permission gate,
//!   writes the audit entry **before** mutation, invokes the native
//!   [`UiActionBackend`] (falling back to bounds-derived [`virtual_input`]
//!   only when no native action is offered), and invalidates the snapshot.

#![deny(missing_docs)]

pub mod act;
pub mod candidates;
pub mod fallback;
pub mod score;

pub use candidates::{enumerate_candidates, ActionCandidate, CandidateList, MAX_CANDIDATES};
pub use fallback::execute_pointer_fallback;

use serde::{Deserialize, Serialize};
use std::future::Future;
use std::sync::Arc;
use thiserror::Error;
use ui_introspection::{CoordSpace, UITreeNode};
use virtual_input::{InputEngine, SessionTarget};

/// Typed errors returned by `ui-action`.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
#[serde(tag = "code", content = "message")]
pub enum ActionError {
    /// The caller acted on a snapshot revision that is no longer current.
    #[error("stale revision: expected {expected}, actual {actual}")]
    StaleRevision {
        /// Revision supplied by the caller.
        expected: u64,
        /// Current live snapshot revision.
        actual: u64,
    },
    /// The target node is no longer present in the live snapshot.
    #[error("target node `{0}` is gone")]
    NodeGone(String),
    /// The node is disabled or does not offer the requested action.
    #[error("action `{action}` not offered for node `{node_id}`: {reason}")]
    ActionNotOffered {
        /// Target node id.
        node_id: String,
        /// Requested action name.
        action: String,
        /// Why the action could not run.
        reason: String,
    },
    /// The permission gate denied the mutation.
    #[error("permission denied: {0}")]
    PermissionDenied(String),
    /// Node `CoordSpace` does not match the session's `CoordSpace`.
    #[error("coordinate space mismatch: {0}")]
    CoordinateSpaceMismatch(String),
    /// Underlying input/backend failure.
    #[error("execution failed: {0}")]
    ExecutionFailed(String),
}

/// Request payload for `ui.act`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActRequest {
    /// Target seat (`agent_desktop` or `takeover`).
    pub session: SessionTarget,
    /// Node identifier from a `ui.candidates` shortlist.
    pub node_id: String,
    /// Action verb (e.g. `"click"`, `"press"`, `"type_text"`).
    pub action: String,
    /// Optional action argument (e.g. text to type).
    #[serde(default)]
    pub args: Option<serde_json::Value>,
    /// Snapshot revision that produced `node_id`.
    pub revision: u64,
    /// Optional caller-supplied correlation id for audit logs.
    #[serde(default)]
    pub request_id: Option<String>,
}

/// Audit record written **before** any mutation executes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionAuditEntry {
    /// Correlation id for this action request.
    pub request_id: String,
    /// Target session.
    pub session: SessionTarget,
    /// Resolved node identifier.
    pub node_id: String,
    /// Requested action verb.
    pub action: String,
    /// Execution method (`"atspi"` or `"virtual-input"`).
    pub method: String,
    /// Snapshot revision at execution time.
    pub revision: u64,
}

/// Result returned by `ui.act`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActResult {
    /// Whether the action completed.
    pub ok: bool,
    /// Execution method (`"atspi"` or `"virtual-input"`).
    pub method: String,
    /// New snapshot revision after invalidation.
    pub revision: u64,
    /// Latency in milliseconds.
    pub latency_ms: u64,
}

/// Read-only snapshot source (`ui-introspection` facade seam).
pub trait SnapshotSource: Send + Sync + 'static {
    /// Returns the current snapshot and its revision.
    fn current_snapshot(&self) -> impl Future<Output = Result<UITreeNode, ActionError>> + Send;

    /// Invalidates the snapshot cache and returns the new revision.
    fn invalidate(&self) -> impl Future<Output = Result<u64, ActionError>> + Send;
}

/// Native accessibility action backend (AT-SPI on Linux).
///
/// Mirrors the `UiActionBackend` contract specified in `modules/ui-action.md`
/// so it can be moved directly into `backend-trait` once existing files are
/// ready to be updated.
pub trait UiActionBackend: Send + Sync + 'static {
    /// Lists native action names offered by `node_id` (empty if none).
    fn actions(
        &self,
        node_id: &str,
    ) -> impl Future<Output = Result<Vec<String>, ActionError>> + Send;

    /// Invokes a native action on `node_id`.
    fn invoke(
        &self,
        node_id: &str,
        action: &str,
        args: Option<serde_json::Value>,
    ) -> impl Future<Output = Result<(), ActionError>> + Send;
}

/// Permission gate seam (backed by `fs-permission-gate` in the daemon).
pub trait ActionGate: Send + Sync + 'static {
    /// Authorizes a single UI mutation against `node_id` and `action`.
    fn authorize(
        &self,
        session: SessionTarget,
        node_id: &str,
        action: &str,
    ) -> impl Future<Output = Result<(), ActionError>> + Send;
}

/// Synchronous-intent audit sink called **before** any mutation runs.
pub trait AuditSink: Send + Sync + 'static {
    /// Records the pre-mutation intent.
    fn record(
        &self,
        entry: ActionAuditEntry,
    ) -> impl Future<Output = Result<(), ActionError>> + Send;
}

/// Main facade for `ui.candidates` and `ui.act`.
pub struct ActionService<S, B, G, A> {
    pub(crate) snapshots: Arc<S>,
    pub(crate) backend: Arc<B>,
    pub(crate) gate: Arc<G>,
    pub(crate) audit: Arc<A>,
    pub(crate) input: Arc<InputEngine>,
    pub(crate) session_coord_space: CoordSpace,
}

impl<S, B, G, A> ActionService<S, B, G, A>
where
    S: SnapshotSource,
    B: UiActionBackend,
    G: ActionGate,
    A: AuditSink,
{
    /// Creates a new `ActionService`.
    pub fn new(
        snapshots: Arc<S>,
        backend: Arc<B>,
        gate: Arc<G>,
        audit: Arc<A>,
        input: Arc<InputEngine>,
        session_coord_space: CoordSpace,
    ) -> Self {
        Self {
            snapshots,
            backend,
            gate,
            audit,
            input,
            session_coord_space,
        }
    }

    /// Enumerates at most `limit` (capped at [`MAX_CANDIDATES`] = 32)
    /// deterministic actionable candidates for `task`.
    pub async fn candidates(
        &self,
        task: &str,
        session: SessionTarget,
        limit: usize,
    ) -> Result<CandidateList, ActionError> {
        let tree = self.snapshots.current_snapshot().await?;
        Ok(enumerate_candidates(&tree, task, session, limit))
    }

    /// Executes one safe, named action against a resolved node.
    pub async fn act(&self, req: ActRequest) -> Result<ActResult, ActionError> {
        act::execute_act(self, req).await
    }
}
