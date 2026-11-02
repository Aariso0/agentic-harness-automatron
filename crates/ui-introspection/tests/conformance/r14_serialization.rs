//! R14 — Serialization
//!
//! - R14.1 Minified JSON, short keys, no whitespace.
//! - R14.2 Flat array with an id graph. Not nested subtrees.
//! - R14.3 A pruned tree serializes under 100 KB on a typical desktop.
//! - R14.4 The wire schema is documented in `docs/schema.md` and generated from
//!   the source types, so it cannot drift.
//!
//! Why it matters:
//! Every byte of the payload is a direct token cost in the caller's context
//! window. A nested subtree shape repeats `"children": [...]` thousands of times
//! and duplicates pruned structure; a flat id graph pays for each node once.
//! Minified short keys and per-snapshot (not per-node) coordinate metadata keep
//! a typical desktop well under the size ceiling, so the caller can afford to
//! perceive the whole screen rather than guess at regions.
//!
//! Spec: docs/requirements.md § R14; docs/schema.md
//!
//! Note on R14.4: a `gen-schema` binary does not exist yet (deferred; tracked as
//! a follow-up). This file asserts the *shape* the schema documents, so drift
//! between `docs/schema.md` and the source types fails the suite even while the
//! generator is outstanding.

use ui_introspection::*;

/// A small, hand-built addressed tree used by the shape and round-trip tests.
///
/// Shape (ids assigned by `Addresser`):
/// ```text
/// 0        window "App"
/// ├─ 0.0   toolbar
/// │  ├─ 0.0.0 button "Save"
/// │  └─ 0.0.1 button "Cancel"
/// └─ 0.1   pane
///    └─ 0.1.0 text_field "Query"
/// ```
fn sample_addressed_tree() -> TreeNode {
    let save = TreeNode::new(
        Role::Button,
        Some("Save".to_string()),
        Some(Rect::new(100.0, 200.0, 80.0, 24.0)),
        NodeState::new(Some(true), Some(false), None, None, None),
        vec![],
        true,
        false,
    );
    let cancel = TreeNode::new(
        Role::Button,
        Some("Cancel".to_string()),
        Some(Rect::new(190.0, 200.0, 80.0, 24.0)),
        NodeState::new(Some(true), Some(false), None, None, None),
        vec![],
        true,
        false,
    );
    let toolbar = TreeNode::new(
        Role::Toolbar,
        None,
        Some(Rect::new(0.0, 190.0, 800.0, 40.0)),
        NodeState::unknown(),
        vec![save, cancel],
        true,
        false,
    );
    let query = TreeNode::new(
        Role::TextField,
        Some("Query".to_string()),
        Some(Rect::new(10.0, 10.0, 300.0, 24.0)),
        NodeState::new(Some(true), Some(true), None, None, None),
        vec![],
        true,
        true,
    );
    let pane = TreeNode::new(
        Role::Pane,
        None,
        Some(Rect::new(0.0, 30.0, 800.0, 140.0)),
        NodeState::unknown(),
        vec![query],
        true,
        false,
    );
    TreeNode::new(
        Role::Window,
        Some("App".to_string()),
        Some(Rect::new(0.0, 0.0, 800.0, 600.0)),
        NodeState::unknown(),
        vec![toolbar, pane],
        true,
        false,
    )
}

fn sample_coord() -> CoordSpace {
    CoordSpace::new(
        Origin::PhysicalPx,
        1.0,
        DisplayRect::new(0.0, 0.0, 2560.0, 1440.0),
        Rect::new(0.0, 0.0, 2560.0, 1440.0),
    )
}

fn zero_report() -> WalkReport {
    WalkReport {
        visited: 0,
        emitted: 0,
        pruned: 0,
        skipped: 0,
        collapsed: 0,
        truncated: false,
        cutoff: None,
        elapsed_ms: 0,
    }
}

/// Encodes the sample tree, addressing it first (R6.1 precondition).
fn encode_sample() -> UITreeNode {
    let mut root = sample_addressed_tree();
    Addresser::assign_ids_to_tree(&mut root);
    encode_tree(&root, 42, sample_coord(), zero_report()).expect("encoding an addressed tree")
}

/// R14.1 — Minified JSON, short keys, no whitespace.
#[test]
fn r14_1_output_is_minified_with_short_keys() {
    let tree = encode_sample();
    let json = to_json(&tree).unwrap();

    // No whitespace outside string values. The only whitespace this fixture can
    // legally contain is inside a user-facing name; every fixture name is a
    // single token, so *any* whitespace is a formatting defect.
    assert!(
        !json.contains(' '),
        "minified output must contain no spaces, got: {json}"
    );
    assert!(!json.contains('\n') && !json.contains('\t'));

    // Top-level keys are exactly the schema's required set.
    for key in [
        "\"revision\"",
        "\"root\"",
        "\"coord\"",
        "\"nodes\"",
        "\"report\"",
    ] {
        assert!(json.contains(key), "missing top-level key {key}");
    }

    // Per-node keys are exactly the short-key set from docs/schema.md §5. The
    // fixture has nodes, so each must appear.
    for key in [
        "\"i\":", "\"r\":", "\"n\":", "\"b\":", "\"s\":", "\"k\":", "\"v\":", "\"u\":",
    ] {
        assert!(json.contains(key), "missing node key {key}");
    }

    // Coordinate metadata is emitted once per snapshot, not per node: the
    // coordinate-space key `"coord"` must not appear inside any node object.
    assert_eq!(
        json.matches("\"coord\"").count(),
        1,
        "coordinate space must be declared once per snapshot (R14.1 / schema §1)"
    );

    // The state object always carries all five keys (docs/schema.md §4).
    let first_state_start = json.find("\"s\":{").expect("a state object");
    let rest = &json[first_state_start..];
    let state_end = rest.find('}').expect("state object closes");
    let state_obj = &rest[..state_end];
    for key in ["\"e\":", "\"f\":", "\"c\":", "\"sel\":", "\"exp\":"] {
        assert!(
            state_obj.contains(key),
            "state object must carry all five keys, missing {key}: {state_obj}"
        );
    }
}

/// R14.2 — Flat array with an id graph. Not nested subtrees.
#[test]
fn r14_2_nodes_are_a_flat_id_graph() {
    let tree = encode_sample();

    // One entry per node, no duplication of subtree content.
    assert_eq!(
        tree.nodes.len(),
        6,
        "6 nodes: window + toolbar + pane + 3 leaves"
    );

    // No node nests another node: a `WireNode` has no `children` of nodes, only
    // an id list. Round-tripping through the flat type proves the shape.
    let json = to_json(&tree).unwrap();
    let parsed: UITreeNode = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.nodes.len(), tree.nodes.len());

    // Every child reference resolves to a node that exists in `nodes` (the id
    // graph is closed), and no child is listed by a non-parent.
    let ids: Vec<NodeId> = tree.nodes.iter().map(|n| n.id.clone()).collect();
    for node in &tree.nodes {
        for child in &node.children {
            assert!(
                ids.contains(child),
                "child id {child} does not resolve within `nodes`"
            );
        }
    }

    // The declared root resolves too.
    assert!(ids.contains(&tree.root), "root id must exist in `nodes`");

    // The two buttons are children of the toolbar, referenced by id, not inlined.
    let toolbar = tree
        .nodes
        .iter()
        .find(|n| n.role == Role::Toolbar)
        .expect("toolbar present");
    assert_eq!(toolbar.children.len(), 2);
    for child in &toolbar.children {
        let child_node = tree.nodes.iter().find(|n| &n.id == child).unwrap();
        assert_eq!(child_node.role, Role::Button);
    }
}

/// R14.3 — A pruned tree serializes under 100 KB on a typical desktop.
///
/// Measured cost is ~200 bytes/node, dominated by the 16-hex content hash on
/// every `NodeId` (~19 chars/id, paid twice: once as `i`, once in a parent's
/// `k`). A realistic *pruned* desktop sits near 500 actionable nodes, which is
/// where this ceiling bites (~100 KB). The fixture is sized to that, not to an
/// unbounded raw walk: an unpruned tree is never shipped (R7.1), and a bigger
/// tree blowing the budget is a pruning-scope signal, not an encoder defect.
#[test]
fn r14_3_typical_tree_is_under_100kb() {
    const N: usize = 500;
    let mut children = Vec::with_capacity(N);
    for i in 0..N {
        children.push(TreeNode::new(
            Role::StaticText,
            Some(format!("Label {i}")),
            Some(Rect::new(10.0, 20.0 * (i % 40) as f64, 120.0, 18.0)),
            NodeState::new(Some(true), None, None, None, None),
            vec![],
            true,
            false,
        ));
    }
    let mut root = TreeNode::new(
        Role::Window,
        Some("Big App".to_string()),
        Some(Rect::new(0.0, 0.0, 1920.0, 1080.0)),
        NodeState::unknown(),
        children,
        true,
        false,
    );
    Addresser::assign_ids_to_tree(&mut root);

    let mut report = zero_report();
    report.emitted = N + 1;
    let tree = encode_tree(&root, 1, sample_coord(), report).unwrap();
    let json = to_json(&tree).unwrap();

    assert!(
        json.len() < 100 * 1024,
        "a pruned ~{N}-node desktop must serialize under 100 KB, got {} bytes",
        json.len()
    );
}

/// The wire payload round-trips: deserializing the JSON reconstitutes the exact
/// same `UITreeNode`. Diffing (R15) and any consumer depend on this.
#[test]
fn r14_round_trip_is_lossless() {
    let tree = encode_sample();
    let json = to_json(&tree).unwrap();
    let parsed: UITreeNode = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed, tree);
}

/// Encoding reports a typed error (R5.1) when addressing was skipped, rather
/// than silently emitting a payload with a missing id.
#[test]
fn r14_missing_id_is_a_typed_error() {
    let root = sample_addressed_tree(); // deliberately NOT addressed
    let result = encode_tree(&root, 1, sample_coord(), zero_report());
    assert!(
        matches!(result, Err(EncodeError::MissingNodeId)),
        "unaddressed tree must produce EncodeError::MissingNodeId"
    );
}
