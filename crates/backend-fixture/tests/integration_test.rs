use backend_fixture::{FixtureBackend, FixtureNode, Rect};
use backend_trait::{NodeError, UiBackend, UiNode};
use std::sync::Arc;

#[test]
fn test_retrieve_root_node() {
    let backend = FixtureBackend::new("root_0");

    let root_node = FixtureNode::new(
        "root_0",
        "window",
        Some("Main Application".to_string()),
        Some(Rect::new(0.0, 0.0, 1920.0, 1080.0)),
    );

    backend.add_node(Arc::new(std::sync::RwLock::new(root_node)));

    let retrieved = backend.get_root().expect("Failed to get root node");

    assert_eq!(retrieved.id(), "root_0");
    assert_eq!(retrieved.role(), "window");
    assert_eq!(retrieved.name().as_deref(), Some("Main Application"));
}

#[test]
fn test_stale_node_error() {
    let backend = FixtureBackend::new("root_0");

    let result = backend.get_node("deleted_button_123");

    assert!(matches!(result, Err(NodeError::StaleNode)));
}
