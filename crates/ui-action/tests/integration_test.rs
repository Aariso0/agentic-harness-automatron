use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::Mutex;
use ui_action::{
    ActRequest, ActionAuditEntry, ActionError, ActionGate, ActionService, AuditSink,
    SnapshotSource, UiActionBackend, MAX_CANDIDATES,
};
use ui_introspection::{
    CoordSpace, DisplayRect, NodeId, NodeState, Rect, Role, StructuralPath, UITreeNode, WalkReport,
    WireNode,
};
use virtual_input::{
    AgentSeat, AgentSeatCapabilities, AgentSeatTransport, InputEngine, InputError, MouseButton,
    SessionTarget, TakeoverController, UnavailableTakeoverDevice,
};

fn default_space() -> CoordSpace {
    CoordSpace::new(
        ui_introspection::Origin::PhysicalPx,
        1.0,
        DisplayRect::new(0.0, 0.0, 1920.0, 1080.0),
        Rect::new(0.0, 0.0, 1920.0, 1080.0),
    )
}

fn node_id(idx: usize) -> NodeId {
    NodeId::new(StructuralPath::new(vec![0, idx]), None)
}

fn make_node(idx: usize, role: Role, name: &str, enabled: Option<bool>, visible: bool) -> WireNode {
    WireNode {
        id: node_id(idx),
        role,
        name: Some(name.to_string()),
        bounds: Some(Rect::new(10.0, 20.0, 80.0, 30.0)),
        state: NodeState::new(enabled, Some(false), None, None, None),
        children: Vec::new(),
        visible,
        untrusted: false,
    }
}

fn make_tree(revision: u64, nodes: Vec<WireNode>) -> UITreeNode {
    UITreeNode {
        revision,
        root: NodeId::new(StructuralPath::root(), None),
        coord: default_space(),
        report: WalkReport {
            visited: nodes.len(),
            emitted: nodes.len(),
            pruned: 0,
            skipped: 0,
            collapsed: 0,
            truncated: false,
            cutoff: None,
            elapsed_ms: 1,
        },
        nodes,
    }
}

struct MockSnapshots {
    tree: Mutex<UITreeNode>,
    revision: AtomicU64,
}

impl MockSnapshots {
    fn new(tree: UITreeNode) -> Self {
        let rev = tree.revision;
        Self {
            tree: Mutex::new(tree),
            revision: AtomicU64::new(rev),
        }
    }

    async fn bump_revision(&self) -> u64 {
        let next = self.revision.fetch_add(1, Ordering::AcqRel) + 1;
        self.tree.lock().await.revision = next;
        next
    }
}

impl SnapshotSource for MockSnapshots {
    async fn current_snapshot(&self) -> Result<UITreeNode, ActionError> {
        Ok(self.tree.lock().await.clone())
    }

    async fn invalidate(&self) -> Result<u64, ActionError> {
        Ok(self.bump_revision().await)
    }
}

#[derive(Default)]
struct MockBackend {
    offered: Mutex<Vec<String>>,
    invoked: Mutex<Vec<String>>,
    order: Arc<Mutex<Vec<String>>>,
}

impl UiActionBackend for MockBackend {
    async fn actions(&self, _node_id: &str) -> Result<Vec<String>, ActionError> {
        Ok(self.offered.lock().await.clone())
    }

    async fn invoke(
        &self,
        node_id: &str,
        action: &str,
        _args: Option<serde_json::Value>,
    ) -> Result<(), ActionError> {
        self.order.lock().await.push("invoke".to_string());
        self.invoked
            .lock()
            .await
            .push(format!("{node_id}:{action}"));
        Ok(())
    }
}

struct AllowGate;
impl ActionGate for AllowGate {
    async fn authorize(
        &self,
        _session: SessionTarget,
        _node_id: &str,
        _action: &str,
    ) -> Result<(), ActionError> {
        Ok(())
    }
}

struct DenyGate;
impl ActionGate for DenyGate {
    async fn authorize(
        &self,
        _session: SessionTarget,
        _node_id: &str,
        _action: &str,
    ) -> Result<(), ActionError> {
        Err(ActionError::PermissionDenied("blocked by policy".to_string()))
    }
}

#[derive(Default)]
struct MockAudit {
    entries: Mutex<Vec<ActionAuditEntry>>,
    order: Arc<Mutex<Vec<String>>>,
}

impl AuditSink for MockAudit {
    async fn record(&self, entry: ActionAuditEntry) -> Result<(), ActionError> {
        self.order.lock().await.push("audit".to_string());
        self.entries.lock().await.push(entry);
        Ok(())
    }
}

#[derive(Default)]
struct MockAgentTransport {
    clicks: Mutex<Vec<(f64, f64)>>,
}

impl AgentSeatTransport for MockAgentTransport {
    fn capabilities(&self) -> AgentSeatCapabilities {
        AgentSeatCapabilities::FULL
    }
    async fn move_pointer(&self, x: f64, y: f64) -> Result<(), InputError> {
        self.clicks.lock().await.push((x, y));
        Ok(())
    }
    async fn button(&self, _button: MouseButton, _pressed: bool) -> Result<(), InputError> {
        Ok(())
    }
    async fn scroll(&self, _dx: f64, _dy: f64) -> Result<(), InputError> {
        Ok(())
    }
    async fn keysym(&self, _keysym: u32, _pressed: bool) -> Result<(), InputError> {
        Ok(())
    }
    async fn type_text(&self, _text: String) -> Result<(), InputError> {
        Ok(())
    }
}

fn build_service(
    nodes: Vec<WireNode>,
    offered_actions: Vec<String>,
) -> (
    ActionService<MockSnapshots, MockBackend, AllowGate, MockAudit>,
    Arc<MockSnapshots>,
    Arc<MockBackend>,
    Arc<MockAudit>,
    Arc<Mutex<Vec<String>>>,
) {
    let order = Arc::new(Mutex::new(Vec::new()));
    let snapshots = Arc::new(MockSnapshots::new(make_tree(1, nodes)));
    let backend = Arc::new(MockBackend {
        offered: Mutex::new(offered_actions),
        invoked: Mutex::new(Vec::new()),
        order: Arc::clone(&order),
    });
    let audit = Arc::new(MockAudit {
        entries: Mutex::new(Vec::new()),
        order: Arc::clone(&order),
    });
    let input = Arc::new(InputEngine::new(
        AgentSeat::new(default_space(), MockAgentTransport::default()),
        TakeoverController::new(default_space(), UnavailableTakeoverDevice),
    ));
    let service = ActionService::new(
        Arc::clone(&snapshots),
        Arc::clone(&backend),
        Arc::new(AllowGate),
        Arc::clone(&audit),
        input,
        default_space(),
    );
    (service, snapshots, backend, audit, order)
}

#[tokio::test]
async fn candidates_are_deterministic_and_capped_at_32() {
    let nodes: Vec<WireNode> = (0..45)
        .map(|i| make_node(i, Role::Button, &format!("Save {i}"), Some(true), true))
        .collect();
    let (service, _, _, _, _) = build_service(nodes, vec!["click".to_string()]);

    let list = service
        .candidates("save", SessionTarget::AgentDesktop, 100)
        .await
        .expect("candidates");
    assert_eq!(list.candidates.len(), MAX_CANDIDATES);
    assert_eq!(list.revision, 1);
}

#[tokio::test]
async fn stale_revision_between_candidates_and_act_is_rejected() {
    let nodes = vec![make_node(1, Role::Button, "Save", Some(true), true)];
    let (service, snapshots, _, audit, _) = build_service(nodes, vec!["click".to_string()]);

    let list = service
        .candidates("save", SessionTarget::AgentDesktop, 10)
        .await
        .expect("candidates");
    snapshots.bump_revision().await;

    let err = service
        .act(ActRequest {
            session: SessionTarget::AgentDesktop,
            node_id: list.candidates[0].node_id.clone(),
            action: "click".to_string(),
            args: None,
            revision: list.revision,
            request_id: None,
        })
        .await
        .expect_err("stale revision must fail");
    assert!(matches!(err, ActionError::StaleRevision { expected: 1, actual: 2 }));
    assert!(audit.entries.lock().await.is_empty());
}

#[tokio::test]
async fn gone_node_returns_node_gone() {
    let nodes = vec![make_node(1, Role::Button, "Save", Some(true), true)];
    let (service, _, _, _, _) = build_service(nodes, vec!["click".to_string()]);

    let err = service
        .act(ActRequest {
            session: SessionTarget::AgentDesktop,
            node_id: "missing-node".to_string(),
            action: "click".to_string(),
            args: None,
            revision: 1,
            request_id: None,
        })
        .await
        .expect_err("gone node");
    assert!(matches!(err, ActionError::NodeGone(_)));
}

#[tokio::test]
async fn disabled_node_is_refused() {
    let nodes = vec![make_node(1, Role::Button, "Save", Some(false), true)];
    let (service, _, _, _, _) = build_service(nodes, vec!["click".to_string()]);

    let err = service
        .act(ActRequest {
            session: SessionTarget::AgentDesktop,
            node_id: "0.1".to_string(),
            action: "click".to_string(),
            args: None,
            revision: 1,
            request_id: None,
        })
        .await
        .expect_err("disabled node");
    assert!(matches!(err, ActionError::ActionNotOffered { .. }));
}

#[tokio::test]
async fn audit_is_written_before_native_invoke_and_revision_advances() {
    let nodes = vec![make_node(1, Role::Button, "Save", Some(true), true)];
    let (service, _, backend, audit, order) = build_service(nodes, vec!["click".to_string()]);

    let res = service
        .act(ActRequest {
            session: SessionTarget::AgentDesktop,
            node_id: "0.1".to_string(),
            action: "click".to_string(),
            args: None,
            revision: 1,
            request_id: Some("req-42".to_string()),
        })
        .await
        .expect("act ok");
    assert!(res.ok);
    assert_eq!(res.method, "atspi");
    assert_eq!(res.revision, 2);

    assert_eq!(*order.lock().await, vec!["audit", "invoke"]);
    assert_eq!(backend.invoked.lock().await.len(), 1);
    assert_eq!(audit.entries.lock().await[0].request_id, "req-42");
}

#[tokio::test]
async fn falls_back_to_virtual_input_when_no_native_action_offered() {
    let nodes = vec![make_node(1, Role::Button, "Save", Some(true), true)];
    let (service, _, backend, audit, _) = build_service(nodes, Vec::new());

    let res = service
        .act(ActRequest {
            session: SessionTarget::AgentDesktop,
            node_id: "0.1".to_string(),
            action: "click".to_string(),
            args: None,
            revision: 1,
            request_id: None,
        })
        .await
        .expect("fallback act ok");
    assert!(res.ok);
    assert_eq!(res.method, "virtual-input");
    assert!(backend.invoked.lock().await.is_empty());
    assert_eq!(audit.entries.lock().await[0].method, "virtual-input");
}

#[tokio::test]
async fn permission_denial_blocks_mutation_and_skips_audit() {
    let snapshots = Arc::new(MockSnapshots::new(make_tree(
        1,
        vec![make_node(1, Role::Button, "Save", Some(true), true)],
    )));
    let backend = Arc::new(MockBackend {
        offered: Mutex::new(vec!["click".to_string()]),
        ..Default::default()
    });
    let audit = Arc::new(MockAudit::default());
    let input = Arc::new(InputEngine::new(
        AgentSeat::new(default_space(), MockAgentTransport::default()),
        TakeoverController::new(default_space(), UnavailableTakeoverDevice),
    ));
    let service = ActionService::new(
        snapshots,
        Arc::clone(&backend),
        Arc::new(DenyGate),
        Arc::clone(&audit),
        input,
        default_space(),
    );

    let err = service
        .act(ActRequest {
            session: SessionTarget::AgentDesktop,
            node_id: "0.1".to_string(),
            action: "click".to_string(),
            args: None,
            revision: 1,
            request_id: None,
        })
        .await
        .expect_err("denied");
    assert!(matches!(err, ActionError::PermissionDenied(_)));
    assert!(backend.invoked.lock().await.is_empty());
    assert!(audit.entries.lock().await.is_empty());
}
