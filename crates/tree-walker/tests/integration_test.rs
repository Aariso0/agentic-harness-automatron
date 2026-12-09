use backend_fixture::{FixtureBackend, FixtureNode};
use backend_trait::UiNode;
use std::sync::{Arc, RwLock};
use tree_walker::DfsWalker;

#[test]
fn test_dfs_traversal_order() {
    let backend = FixtureBackend::new("root");

    let mut root_node = FixtureNode::new("root", "window", None, None);
    let mut child_1 = FixtureNode::new("child_1", "pane", None, None);
    let child_2 = FixtureNode::new("child_2", "button", None, None);
    let grandchild_1 = FixtureNode::new("grandchild_1", "text", None, None);

    child_1.add_child(grandchild_1);
    root_node.add_child(child_1);
    root_node.add_child(child_2);

    let root_arc = Arc::new(RwLock::new(root_node));

    backend.add_node(root_arc.clone());

    let root_read = root_arc.read().unwrap();
    let child_1_arc = root_read.children[0].clone();
    let child_2_arc = root_read.children[1].clone();

    let child_1_read = child_1_arc.read().unwrap();
    let grandchild_1_arc = child_1_read.children[0].clone();

    drop(child_1_read);
    drop(root_read);

    backend.add_node(child_1_arc);
    backend.add_node(child_2_arc);
    backend.add_node(grandchild_1_arc);

    let walker = DfsWalker::new(&backend, "root".to_string());

    let visited_ids: Vec<String> = walker.map(|node| node.id()).collect();

    let expected_order = vec!["root", "child_1", "grandchild_1", "child_2"];

    assert_eq!(visited_ids, expected_order);
}
