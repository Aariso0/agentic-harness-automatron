use backend_fixture::{FixtureBackend, FixtureNode, Rect};
use backend_trait::{NodeError, UiBackend, UiNode};
use std::sync::Arc;

#[test]
fn test_retrieve_root_node() {
    // 1. Setup: Create our mock environment
    let backend = FixtureBackend::new("root_0");

    // 2. Create a mock desktop window node
    let root_node = FixtureNode::new(
        "root_0",
        "window",
        Some("Main Application".to_string()),
        Some(Rect::new(0.0, 0.0, 1920.0, 1080.0)),
    );

    // 3. Add it to the backend (simulating the OS having this window)
    backend.add_node(Arc::new(std::sync::RwLock::new(root_node)));

    // 4. Act: The AI queries the backend for the root node
    let retrieved = backend.get_root().expect("Failed to get root node");

    // 5. Assert: Verify the data matches
    assert_eq!(retrieved.id(), "root_0");
    assert_eq!(retrieved.role(), "window");
    assert_eq!(retrieved.name().as_deref(), Some("Main Application"));
}

#[test]
fn test_stale_node_error() {
    let backend = FixtureBackend::new("root_0");

    // We intentionally ask for a node ID that doesn't exist in the HashMap.
    // This simulates a UI button disappearing right before the AI tries to click it.
    let result = backend.get_node("deleted_button_123");

    // We assert that the backend correctly returns our specific StaleNode error
    assert!(matches!(result, Err(NodeError::StaleNode)));
}
