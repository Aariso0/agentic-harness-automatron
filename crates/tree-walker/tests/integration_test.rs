use backend_fixture::{FixtureBackend, FixtureNode};
use backend_trait::UiNode;
use std::sync::{Arc, RwLock};
use tree_walker::DfsWalker;

#[test]
fn test_dfs_traversal_order() {
    let backend = FixtureBackend::new("root");

    // 1. Build the nodes
    let mut root_node = FixtureNode::new("root", "window", None, None);
    let mut child_1 = FixtureNode::new("child_1", "pane", None, None);
    let child_2 = FixtureNode::new("child_2", "button", None, None);
    let grandchild_1 = FixtureNode::new("grandchild_1", "text", None, None);

    // 2. Link them together
    child_1.add_child(grandchild_1);
    root_node.add_child(child_1);
    root_node.add_child(child_2);

    // 3. Wrap root in thread-safe pointers
    let root_arc = Arc::new(RwLock::new(root_node));

    // 4. Add the root to the OS map
    backend.add_node(root_arc.clone());

    // 5. CRITICAL FIX: Extract the children and add them to the OS map
    // so `backend.get_node(id)` can actually find them!
    let root_read = root_arc.read().unwrap();
    let child_1_arc = root_read.children[0].clone();
    let child_2_arc = root_read.children[1].clone();

    let child_1_read = child_1_arc.read().unwrap();
    let grandchild_1_arc = child_1_read.children[0].clone();

    // 1. Explicitly drop the read lock so we stop borrowing child_1_arc
    drop(child_1_read);
    // 2. Drop the root lock as well to be completely clean
    drop(root_read);

    // Now we can safely move the Arcs!
    backend.add_node(child_1_arc);
    backend.add_node(child_2_arc);
    backend.add_node(grandchild_1_arc);

    // 6. Initialize your walker
    let walker = DfsWalker::new(&backend, "root".to_string());

    // 7. Collect all visited node IDs into a list
    //let visited_ids: Vec<String> = walker.map(|node| node.read().unwrap().id.clone()).collect();
    // Again, no `.read().unwrap()`! We just call the trait method.
    let visited_ids: Vec<String> = walker.map(|node| node.id()).collect();

    // 8. Assert the Depth-First Search order is exactly correct
    let expected_order = vec!["root", "child_1", "grandchild_1", "child_2"];

    assert_eq!(visited_ids, expected_order);
}
