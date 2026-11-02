use backend_fixture::{FixtureNode, NodeHandle};
use query_engine::Query;
use std::sync::{Arc, RwLock};

#[test]
fn test_compound_ast_query() {
    // 1. Create a simulated UI button
    let node = FixtureNode::new(
        "btn_submit_1",
        "button",
        Some("Submit Payment".to_string()),
        None,
    );

    // Wrap it in our new elegant handle
    let handle = NodeHandle(Arc::new(RwLock::new(node)));

    // 2. The AI generates a query: (Role == "button" AND Name contains "submit")
    let query =
        Query::RoleEquals("button".to_string()).and(Query::NameContains("submit".to_string()));

    // 3. Act & Assert: The engine should match this node
    // Notice how NameContains handles the case-insensitivity ("Submit" vs "submit")
    assert!(
        query.matches(&handle),
        "The query should have matched the submit button"
    );

    // 4. Negative Test: Should fail if looking for a checkbox
    let bad_query =
        Query::RoleEquals("checkbox".to_string()).and(Query::NameContains("submit".to_string()));

    assert!(
        !bad_query.matches(&handle),
        "The query should reject non-matching roles"
    );
}
