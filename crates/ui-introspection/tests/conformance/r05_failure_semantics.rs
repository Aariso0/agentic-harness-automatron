//! R5 — Failure semantics
//!
//! - R5.1 A failure is a **typed error**, never an empty result. "Extraction
//!   failed" and "there is nothing there" must never be indistinguishable to the
//!   caller.
//! - R5.2 A node that vanishes mid-walk is skipped, counted, and the walk
//!   continues. One bad node must not lose the rest of the tree.
//! - R5.3 An empty `children()` from a node that should have children is
//!   recorded as a leaf, distinct from an empty subtree.
//! - R5.4 A degenerate or absent bounding box yields `None` and marks the node
//!   non-actionable.
//!
//! Why it matters:
//! A caller that cannot tell "extraction failed" from "there is nothing there"
//! concludes the screen is empty — and then either does nothing, or does
//! something unpredictable. D7 makes that distinction a type-level fact.
//!
//! This file asserts the *error-system* half of R5: the typed vocabulary itself.
//! The walk-behaviour half (R5.2 skipped nodes, R5.3 leaves, R5.4 bounds) lands
//! with the tree-walker, which does not exist yet.
//!
//! Spec: docs/requirements.md § R5; docs/decisions.md D7; docs/protocol.md §6

use ui_introspection::IntrospectionError;

/// R5.1 — a failure is a typed error, never an empty result.
///
/// `Result<Vec<T>, IntrospectionError>` distinguishes the two: `Ok(vec![])` is
/// "nothing there"; `Err(_)` is "extraction failed". This test pins that the
/// error type is a real, non-empty, matchable value.
#[test]
fn r5_1_failure_is_a_typed_error_not_an_empty_result() {
    // An empty success is representable and is NOT an error.
    let empty_success: Result<Vec<u32>, IntrospectionError> = Ok(vec![]);
    assert!(
        empty_success.is_ok(),
        "an empty result is a success, not a failure"
    );

    // A failure is a distinct, populated value.
    let failure: Result<Vec<u32>, IntrospectionError> =
        Err(IntrospectionError::BackendUnavailable("no bus".to_string()));
    let err = failure.expect_err("must be an error");
    assert!(!err.to_string().is_empty(), "an error carries a message");
    assert_eq!(err.code(), "BackendUnavailable");
}

/// R5.1 — every protocol §6 code is a distinct variant with the documented
/// `retryable` value, so a caller can branch on the exact failure.
#[test]
fn r5_1_every_code_maps_to_one_variant_with_documented_retryability() {
    // (variant, wire code, retryable) — mirrors docs/protocol.md §6.
    let cases: Vec<(IntrospectionError, &str, bool)> = vec![
        (
            IntrospectionError::BackendUnavailable(String::new()),
            "BackendUnavailable",
            true,
        ),
        (
            IntrospectionError::PermissionDenied(String::new()),
            "PermissionDenied",
            false,
        ),
        (IntrospectionError::Timeout(String::new()), "Timeout", true),
        (
            IntrospectionError::UnsupportedPlatform(String::new()),
            "UnsupportedPlatform",
            false,
        ),
        (
            IntrospectionError::BudgetExceeded(String::new()),
            "BudgetExceeded",
            true,
        ),
        (
            IntrospectionError::ElementStale(String::new()),
            "ElementStale",
            true,
        ),
        (
            IntrospectionError::InvalidQuery {
                span: None,
                near: None,
            },
            "InvalidQuery",
            false,
        ),
        (
            IntrospectionError::InvalidArgument(String::new()),
            "InvalidArgument",
            false,
        ),
        (
            IntrospectionError::Internal(String::new()),
            "Internal",
            false,
        ),
    ];

    let mut codes = std::collections::HashSet::new();
    for (err, code, retryable) in &cases {
        assert_eq!(err.code(), *code, "code mismatch for {err:?}");
        assert_eq!(err.retryable(), *retryable, "retryable mismatch for {code}");
        assert!(codes.insert(*code), "duplicate code {code}");
    }
    assert_eq!(codes.len(), 9, "nine protocol error codes expected");
}

/// R5.2 — a vanished node has its own variant, so the walker can skip-and-count
/// (per R5.2) rather than losing the rest of the tree.
#[test]
fn r5_2_vanished_node_has_a_dedicated_variant() {
    let err = IntrospectionError::ElementStale("0.3.1".to_string());
    assert_eq!(err.code(), "ElementStale");
    assert!(
        err.retryable(),
        "a stale element is retryable — a re-walk may find the tree settled"
    );
}

/// R9.4 — an invalid selector is a typed `InvalidQuery` carrying its span,
/// never a silent empty match. Asserted here because it is an error-system
/// contract; selector *parsing* is exercised by R9.
#[test]
fn r9_4_invalid_query_carries_its_detail() {
    let err = IntrospectionError::InvalidQuery {
        span: Some([7, 4]),
        near: Some("buton[name=]".to_string()),
    };
    assert_eq!(err.code(), "InvalidQuery");
    assert!(
        !err.retryable(),
        "a syntax error will not fix itself on retry"
    );

    match err {
        IntrospectionError::InvalidQuery { span, near } => {
            assert_eq!(span, Some([7, 4]));
            assert_eq!(near.as_deref(), Some("buton[name=]"));
        }
        other => panic!("expected InvalidQuery, got {other:?}"),
    }
}

/// R5.1 (D7) — the core's own, more specific errors roll up into the shared
/// vocabulary with their detail preserved, so nothing is lost at the boundary.
#[test]
fn r5_1_core_errors_roll_up_without_losing_detail() {
    use ui_introspection::AddressError;

    let converted: IntrospectionError = AddressError::EmptyNodeId.into();
    assert_eq!(converted.code(), "Internal");
    assert!(
        converted.to_string().contains("address error"),
        "the originating error's detail survives the conversion"
    );
}
