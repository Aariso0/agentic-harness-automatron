use backend_fixture::{FixtureBackend, FixtureNode};
use backend_trait::UiNode;
use std::sync::{Arc, RwLock};
use tree_pruner::TreePruner;
use tree_walker::DfsWalker;

#[test]
fn test_prunes_layout_noise() {
    let backend = FixtureBackend::new("root");

    let mut root = FixtureNode::new("root", "window", Some("App".to_string()), None);
    let filler = FixtureNode::new("filler_node", "filler", None, None);
    let unnamed_panel = FixtureNode::new("panel_unnamed", "panel", None, None);
    let named_panel = FixtureNode::new("panel_named", "panel", Some("Sidebar".to_string()), None);
    let button = FixtureNode::new("btn_submit", "button", Some("Submit".to_string()), None);

    root.add_child(filler);
    root.add_child(unnamed_panel);
    root.add_child(named_panel);
    root.add_child(button);

    let root_arc = Arc::new(RwLock::new(root));
    backend.add_node(root_arc.clone());

    let root_read = root_arc.read().unwrap();
    let filler_arc = root_read.children[0].clone();
    let unnamed_panel_arc = root_read.children[1].clone();
    let named_panel_arc = root_read.children[2].clone();
    let button_arc = root_read.children[3].clone();

    drop(root_read);

    backend.add_node(filler_arc);
    backend.add_node(unnamed_panel_arc);
    backend.add_node(named_panel_arc);
    backend.add_node(button_arc);

    let walker = DfsWalker::new(&backend, "root".to_string());

    let pruner = TreePruner::new(walker);

    let surviving_ids: Vec<String> = pruner.map(|node| node.id()).collect();

    let expected_order = vec!["root", "panel_named", "btn_submit"];

    assert_eq!(
        surviving_ids, expected_order,
        "The pruner failed to drop layout noise!"
    );
}
