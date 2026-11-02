//! R1 — Public surface
//!
//! - R1.1 `get_ui_tree` returns a full or partial tree, rooted at the desktop
//!   when `root_id` is absent.
//! - R1.2 `find_element` is a targeted lookup that returns matches.
//! - R1.3 The public API contains **no** verb that clicks, types, moves a
//!   pointer, sends a key, or otherwise mutates screen state.
//!
//! Why it matters:
//! The read path is the harness's perception layer. The moment a mutating verb
//! lives here, an action can be issued outside the input layer's emergency
//! stop, its audit trail, and its permission gate. R1.3 is a property of the
//! *whole* crate, so it is asserted by inspecting every `pub fn` in `src/` —
//! not by testing one function.
//!
//! Spec: docs/requirements.md § R1; docs/decisions.md D1

use std::fs;
use std::path::Path;

use backend_fixture::demo_tree;
use ui_introspection::*;

fn introspector() -> Introspector<backend_fixture::FixtureBackend> {
    Introspector::new(demo_tree(), "fixture")
        .with_platform(normalizer::Platform::Linux)
        .with_cache(TreeCache::with_ttl(std::time::Duration::from_secs(60)))
}

/// Recursively collects `.rs` sources under `dir`.
fn rust_sources(dir: &Path, out: &mut Vec<String>) {
    let entries = fs::read_dir(dir).expect("read source directory");
    for entry in entries {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            rust_sources(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(fs::read_to_string(&path).expect("read source file"));
        }
    }
}

/// Every `pub fn` name in the crate's non-test source.
fn public_fn_names(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let rest = line
                .strip_prefix("pub fn ")
                .or_else(|| line.strip_prefix("pub async fn "))
                .or_else(|| line.strip_prefix("pub const fn "))?;
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            (!name.is_empty()).then_some(name)
        })
        .collect()
}

#[test]
fn r1_1_get_ui_tree_round_trips_against_the_fixture() {
    let tree = introspector()
        .get_ui_tree(&ExtractOptions::default())
        .expect("fixture walk succeeds");

    assert!(tree.revision > 0, "a response carries a revision");
    assert_eq!(tree.root.path().to_string(), "0");
    assert_eq!(tree.report.emitted, tree.nodes.len());
    assert!(!tree.nodes.is_empty());

    // The root is a real node and every child reference resolves.
    let ids: Vec<_> = tree.nodes.iter().map(|node| node.id.clone()).collect();
    assert!(ids.contains(&tree.root));
    for node in &tree.nodes {
        for child in &node.children {
            assert!(
                ids.contains(child),
                "child {child} is present in the flat node array"
            );
        }
    }

    // The payload is the documented wire shape, not a lossy projection.
    let json = serde_json::to_string(&*tree).expect("serialize");
    let round_trip: UITreeNode = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(round_trip.root, tree.root);
    assert_eq!(round_trip.nodes.len(), tree.nodes.len());
}

#[test]
fn r1_1_scoping_to_a_subtree_returns_a_rooted_snapshot() {
    let tree = introspector()
        .get_ui_tree(&ExtractOptions {
            root_id: Some("0.0.2".parse().expect("valid structural path")),
            ..ExtractOptions::default()
        })
        .expect("scoped walk succeeds");

    assert_eq!(tree.root.path().to_string(), "0");
    assert!(tree
        .nodes
        .iter()
        .any(|node| node.name.as_deref() == Some("Save")));
    assert!(!tree
        .nodes
        .iter()
        .any(|node| node.name.as_deref() == Some("Files")));
}

#[test]
fn r1_2_find_element_returns_the_match_and_its_ancestors() {
    let result = introspector()
        .find_element("button[name='Save']", 0, false, TreeBudget::default())
        .expect("valid query");

    assert_eq!(result.matched.len(), 1);
    let matched = result
        .nodes
        .iter()
        .find(|node| node.id == result.matched[0])
        .expect("the matched id is in the flat node array");
    assert_eq!(matched.name.as_deref(), Some("Save"));
}

#[test]
fn r1_2_and_r5_1_a_malformed_query_is_an_error_not_an_empty_result() {
    let err = introspector()
        .find_element("button[name=", 0, false, TreeBudget::default())
        .expect_err("a malformed query must not look like 'no matches'");

    assert_eq!(err.code(), "InvalidQuery");
    assert!(!err.retryable());
}

#[test]
fn r1_3_the_public_surface_has_no_mutating_verbs() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut sources = Vec::new();
    rust_sources(&src, &mut sources);
    assert!(!sources.is_empty(), "the source scan must not be vacuous");

    let mut names: Vec<String> = sources
        .iter()
        .flat_map(|source| public_fn_names(source))
        .collect();
    names.sort();
    names.dedup();

    // Positive control: the two read verbs and the two lifecycle helpers are
    // actually in the scanned surface. A rename that empties the scan fails.
    for expected in ["get_ui_tree", "find_element", "invalidate", "doctor"] {
        assert!(
            names.iter().any(|name| name == expected),
            "expected `pub fn {expected}` in the scanned surface, found: {names:?}"
        );
    }

    // Screen/OS mutation verbs. Read-path accessors (`checked`, `selected`,
    // builders such as `with_content_hash`) are deliberately not here.
    let forbidden = [
        "click",
        "double_click",
        "type_text",
        "typewrite",
        "send_key",
        "send_keys",
        "press_key",
        "key_down",
        "key_up",
        "move_mouse",
        "move_pointer",
        "mouse_down",
        "mouse_up",
        "drag",
        "drop",
        "scroll",
        "activate",
        "invoke",
        "set_text",
        "write_text",
        "focus_element",
    ];

    let violations: Vec<&String> = names
        .iter()
        .filter(|name| {
            forbidden
                .iter()
                .any(|verb| name == verb || name.starts_with(&format!("{verb}_")))
        })
        .collect();

    assert!(
        violations.is_empty(),
        "mutating verbs found in the read-only public surface: {violations:?}"
    );
}

#[test]
fn r1_the_protocol_lifecycle_verbs_are_exposed() {
    let introspector = introspector();
    let first = introspector
        .get_ui_tree(&ExtractOptions::default())
        .expect("fixture walk");

    let revision = introspector.invalidate();
    assert!(
        revision > first.revision,
        "invalidate advances the revision"
    );

    let report = introspector.doctor();
    assert!(report.ok, "the doctor diagnostic ran");
    assert!(report.checks.iter().any(|check| check.name == "backend"));
}
