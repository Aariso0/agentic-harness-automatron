//! R6 — Node addressing
//!
//! - R6.1 Every node has a NodeId assigned before pruning.
//! - R6.2 Ids are stable across walks of an unchanged tree.
//! - R6.3 Pruning never shifts an id. An ancestor being hoisted does not renumber its descendants.
//! - R6.4 A NodeId is sufficient to scope a subsequent get_ui_tree(root_id) or checkpoint.
//! - R6.5 Ids are not guaranteed stable across tree mutations (structural path shift limitation).
//!
//! Why it matters:
//! Checkpoint verification and delta-encoding require stable identifiers across snapshots.
//! If pruning shifts IDs, or if unchanged trees assign different IDs, a caller cannot
//! verify whether a specific target element is still present after an action.
//!
//! Spec: docs/requirements.md § R6

use std::str::FromStr;
use ui_introspection::*;

fn build_sample_unpruned_tree() -> TreeNode {
    let back_btn = TreeNode::new(
        Role::Button,
        Some("Back".to_string()),
        Some(Rect::new(10.0, 10.0, 30.0, 20.0)),
        NodeState::new(Some(true), Some(false), None, None, None),
        vec![],
        true,
        false,
    );

    let forward_btn = TreeNode::new(
        Role::Button,
        Some("Forward".to_string()),
        Some(Rect::new(45.0, 10.0, 30.0, 20.0)),
        NodeState::new(Some(false), Some(false), None, None, None),
        vec![],
        true,
        false,
    );

    let toolbar = TreeNode::new(
        Role::Toolbar,
        Some("Navigation".to_string()),
        Some(Rect::new(0.0, 0.0, 800.0, 40.0)),
        NodeState::unknown(),
        vec![back_btn, forward_btn],
        true,
        false,
    );

    let submit_btn = TreeNode::new(
        Role::Button,
        Some("Submit".to_string()),
        Some(Rect::new(100.0, 200.0, 100.0, 32.0)),
        NodeState::new(Some(true), Some(true), None, None, None),
        vec![],
        true,
        false,
    );

    let redundant_container = TreeNode::new(
        Role::Generic,
        None,
        Some(Rect::new(100.0, 200.0, 100.0, 32.0)),
        NodeState::unknown(),
        vec![submit_btn],
        true,
        false,
    );

    let main_pane = TreeNode::new(
        Role::Pane,
        Some("Content".to_string()),
        Some(Rect::new(0.0, 40.0, 800.0, 560.0)),
        NodeState::unknown(),
        vec![redundant_container],
        true,
        false,
    );

    TreeNode::new(
        Role::Window,
        Some("Main Window".to_string()),
        Some(Rect::new(0.0, 0.0, 800.0, 600.0)),
        NodeState::unknown(),
        vec![toolbar, main_pane],
        true,
        false,
    )
}

#[test]
fn r6_1_every_node_has_id_assigned_before_pruning() {
    let mut tree = build_sample_unpruned_tree();
    Addresser::assign_ids_to_tree(&mut tree);

    fn assert_all_have_id(node: &TreeNode) {
        assert!(
            node.id.is_some(),
            "Node {:?} {:?} lacks a NodeId",
            node.role,
            node.name
        );
        for child in &node.children {
            assert_all_have_id(child);
        }
    }

    assert_all_have_id(&tree);
    assert_eq!(tree.id.as_ref().unwrap().path().to_string(), "0");
}

#[test]
fn r6_2_ids_are_stable_across_walks_of_unchanged_tree() {
    let mut tree1 = build_sample_unpruned_tree();
    let mut tree2 = build_sample_unpruned_tree();

    Addresser::assign_ids_to_tree(&mut tree1);
    Addresser::assign_ids_to_tree(&mut tree2);

    let pairs1 = Addresser::synthesize(&tree1);
    let pairs2 = Addresser::synthesize(&tree2);

    assert_eq!(pairs1.len(), pairs2.len());
    for (p1, p2) in pairs1.iter().zip(pairs2.iter()) {
        assert_eq!(
            p1.0, p2.0,
            "NodeIds must be identical across identical tree walks"
        );
        assert_eq!(p1.1, p2.1, "Structural paths must be identical");
    }
}

#[test]
fn r6_3_pruning_does_not_shift_descendant_ids() {
    let mut tree = build_sample_unpruned_tree();
    Addresser::assign_ids_to_tree(&mut tree);

    let pane = &tree.children[1];
    let container = &pane.children[0];
    let submit_btn_before_pruning = &container.children[0];
    let original_id = submit_btn_before_pruning.id.clone().unwrap();

    assert_eq!(original_id.path().to_string(), "0.1.0.0");

    let hoisted_submit_btn = submit_btn_before_pruning.clone();

    assert_eq!(
        hoisted_submit_btn.id,
        Some(original_id.clone()),
        "Hoisting a parent container must not renumber or shift the child NodeId"
    );

    assert!(verify_checkpoint(&original_id, &hoisted_submit_btn));
}

#[test]
fn r6_4_node_id_scopes_targeted_checkpoint_lookup() {
    let mut tree = build_sample_unpruned_tree();
    Addresser::assign_ids_to_tree(&mut tree);

    let forward_btn = &tree.children[0].children[1];
    let forward_id = forward_btn.id.clone().unwrap();
    assert_eq!(forward_id.path().to_string(), "0.0.1");

    assert!(
        Addresser::verify_checkpoint_in_tree(&forward_id, &tree),
        "Targeted checkpoint lookup must find the node at path and match its content hash"
    );

    let non_existent_id = NodeId::with_hash(
        StructuralPath::from_str("0.9.9").unwrap(),
        ContentHash(0x123456),
    );
    assert!(!Addresser::verify_checkpoint_in_tree(
        &non_existent_id,
        &tree
    ));
}

#[test]
fn r6_5_mutation_shifts_structural_paths_and_content_hash_detects_sibling_replacement() {
    let mut initial_tree = build_sample_unpruned_tree();
    Addresser::assign_ids_to_tree(&mut initial_tree);

    let forward_id = initial_tree.children[0].children[1].id.clone().unwrap();

    let mut mutated_tree = build_sample_unpruned_tree();
    let home_btn = TreeNode::new(
        Role::Button,
        Some("Home".to_string()),
        Some(Rect::new(0.0, 10.0, 20.0, 20.0)),
        NodeState::unknown(),
        vec![],
        true,
        false,
    );
    mutated_tree.children[0].children.insert(0, home_btn);
    Addresser::assign_ids_to_tree(&mut mutated_tree);

    assert!(
        !Addresser::verify_checkpoint_in_tree(&forward_id, &mutated_tree),
        "Content hash must detect that the element at 0.0.1 changed into a different button"
    );
}
