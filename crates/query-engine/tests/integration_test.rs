use backend_fixture::{FixtureNode, NodeHandle};
use query_engine::Query;
use std::sync::{Arc, RwLock};

#[test]
fn test_compound_ast_query() {
    let node = FixtureNode::new(
        "btn_submit_1",
        "button",
        Some("Submit Payment".to_string()),
        None,
    );

    let handle = NodeHandle(Arc::new(RwLock::new(node)));

    let query =
        Query::RoleEquals("button".to_string()).and(Query::NameContains("submit".to_string()));

    assert!(
        query.matches(&handle),
        "The query should have matched the submit button"
    );

    let bad_query =
        Query::RoleEquals("checkbox".to_string()).and(Query::NameContains("submit".to_string()));

    assert!(
        !bad_query.matches(&handle),
        "The query should reject non-matching roles"
    );
}
