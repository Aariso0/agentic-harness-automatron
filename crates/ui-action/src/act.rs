//! Execution flow for `ui.act`:
//!
//! 1. Reject stale revision
//! 2. Re-resolve target node in the live snapshot
//! 3. Refuse disabled nodes (`enabled == Some(false)`)
//! 4. Check offered native actions (AT-SPI first; fallback to `virtual-input`
//!    only when no native action is offered)
//! 5. Ask the permission gate
//! 6. Write the audit entry **before** mutation
//! 7. Invoke native action or bounds-derived `virtual-input` fallback
//! 8. Call `invalidate()` and return the new revision

use crate::fallback::execute_pointer_fallback;
use crate::{
    ActRequest, ActResult, ActionAuditEntry, ActionError, ActionGate, ActionService, AuditSink,
    SnapshotSource, UiActionBackend,
};
use std::time::Instant;

pub(crate) async fn execute_act<S, B, G, A>(
    service: &ActionService<S, B, G, A>,
    req: ActRequest,
) -> Result<ActResult, ActionError>
where
    S: SnapshotSource,
    B: UiActionBackend,
    G: ActionGate,
    A: AuditSink,
{
    let start = Instant::now();

    // 1. Snapshot + revision precondition.
    let tree = service.snapshots.current_snapshot().await?;
    if tree.revision != req.revision {
        return Err(ActionError::StaleRevision {
            expected: req.revision,
            actual: tree.revision,
        });
    }

    // 2. Re-resolve target node.
    let node = tree
        .nodes
        .iter()
        .find(|n| n.id.to_string() == req.node_id)
        .ok_or_else(|| ActionError::NodeGone(req.node_id.clone()))?;

    // 3. Disabled nodes are never actionable.
    if node.state.enabled == Some(false) {
        return Err(ActionError::ActionNotOffered {
            node_id: req.node_id.clone(),
            action: req.action.clone(),
            reason: "node is disabled".to_string(),
        });
    }

    // 4. Check offered native actions.
    let offered = service.backend.actions(&req.node_id).await?;
    let use_native = if offered.is_empty() {
        false
    } else if offered.iter().any(|a| a == &req.action) {
        true
    } else {
        return Err(ActionError::ActionNotOffered {
            node_id: req.node_id.clone(),
            action: req.action.clone(),
            reason: format!("node only offers actions: {offered:?}"),
        });
    };

    let method = if use_native {
        "atspi"
    } else {
        "virtual-input"
    };

    // 5. Permission gate.
    service
        .gate
        .authorize(req.session, &req.node_id, &req.action)
        .await?;

    // 6. Audit BEFORE mutation so a crash mid-action still leaves intent.
    let request_id = req
        .request_id
        .clone()
        .unwrap_or_else(|| format!("act-{}-{}", req.revision, req.node_id));
    service
        .audit
        .record(ActionAuditEntry {
            request_id,
            session: req.session,
            node_id: req.node_id.clone(),
            action: req.action.clone(),
            method: method.to_string(),
            revision: tree.revision,
        })
        .await?;

    // 7. Execute native action or bounds-derived fallback.
    if use_native {
        service
            .backend
            .invoke(&req.node_id, &req.action, req.args)
            .await?;
    } else {
        execute_pointer_fallback(
            &service.input,
            req.session,
            &req.node_id,
            &req.action,
            req.args.as_ref(),
            node.bounds,
            tree.coord,
            service.session_coord_space,
        )
        .await?;
    }

    // 8. Invalidate snapshot and return new revision.
    let new_revision = service.snapshots.invalidate().await?;
    Ok(ActResult {
        ok: true,
        method: method.to_string(),
        revision: new_revision,
        latency_ms: start.elapsed().as_millis() as u64,
    })
}
