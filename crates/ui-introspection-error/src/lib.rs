//! Unified typed errors for the ui-introspection pipeline — the **error-system**
//! module.
//!
//! One error vocabulary, shared by the core crate and every backend crate, so a
//! failure is always a distinct, typed value rather than an empty result. See
//! `docs/decisions.md` D7 ("typed errors, never empty results") and
//! `docs/requirements.md` R5.
//!
//! # Why a separate crate
//!
//! `backend-trait` is a distinct crate from `ui-introspection`. Backends must
//! return the same error type the core speaks, but a backend depending on the
//! core would invert the layering (and pull `serde`/`serde_json` into every
//! platform crate). This crate is a leaf: both sides depend on it, and it
//! depends only on `thiserror`.
//!
//! # What this module does NOT do
//!
//! - **No logging or telemetry.** Reporting a failure is not the same as
//!   recording it; that belongs to the server and CLI shells.
//! - **No recovery logic.** It reports the failure; deciding what to do is the
//!   caller's job.
//! - **No wire format.** The on-wire shape
//!   (`{"code":…,"message":…,"retryable":…,"detail":…}`) is assembled by the
//!   transport shell from [`IntrospectionError::code`] and
//!   [`IntrospectionError::retryable`]. This crate has no `serde` dependency —
//!   keeping it a leaf matters more than convenience here.
//!
//! # The core rule
//!
//! `Err(IntrospectionError::…)` and `Ok(<empty>)` are **different facts**. A
//! successful extraction that found nothing returns an empty success; a failed
//! extraction returns a typed error. Conflating them makes "the screen is
//! empty" and "the backend is dead" indistinguishable to a caller — the single
//! worst failure a perception system can have (D7, R5.1).

use thiserror::Error;

/// A failure anywhere in the introspection pipeline.
///
/// Every variant is a distinct, typed fact. A caller matches on the variant (or
/// reads [`IntrospectionError::code`]) and never has to guess whether an empty
/// result meant "nothing there" or "something broke" (D7, R5.1).
#[derive(Debug, Error)]
pub enum IntrospectionError {
    /// The accessibility layer could not be reached.
    ///
    /// The OS service may be down, or (on macOS) a privacy permission is
    /// missing. Retryable: the service may come back. Run `doctor` to diagnose.
    #[error("the accessibility layer is unavailable: {0}")]
    BackendUnavailable(String),

    /// The OS refused access.
    ///
    /// On macOS this is an ungranted privacy permission. Not retryable without
    /// user action — retrying the same call will fail identically.
    #[error("permission denied: {0}")]
    PermissionDenied(String),

    /// A backend call exceeded the deadline.
    ///
    /// Note: this is a *backend call* timeout, not a walk budget cut. A walk
    /// that hits its own deadline returns a **partial tree** with a
    /// `WalkReport` (R4.4) — it is not this error. Retryable.
    #[error("backend call exceeded the deadline: {0}")]
    Timeout(String),

    /// No backend exists for this OS.
    ///
    /// Not retryable — the platform will not change within this run.
    #[error("unsupported platform: {0}")]
    UnsupportedPlatform(String),

    /// A request asked for a budget the walker cannot satisfy.
    ///
    /// Retryable: the caller can re-issue with a larger budget.
    #[error("budget exceeded: {0}")]
    BudgetExceeded(String),

    /// A node vanished mid-walk.
    ///
    /// The structural target no longer exists on the live tree. Per R5.2 the
    /// walker *skips and counts* such a node and continues; this variant exists
    /// for the case where the failure is surfaced to the caller directly (for
    /// example, a checkpoint that could not be resolved). Retryable: a re-walk
    /// may find the tree settled.
    #[error("element is stale or no longer exists: {0}")]
    ElementStale(String),

    /// A selector's syntax is invalid.
    ///
    /// Not retryable without correcting the query. `span` is `[offset, length]`
    /// into the query string; `near` is a short excerpt for display. Loud by
    /// design: a selector that silently matched nothing would be
    /// indistinguishable from a correct "not found" (R9.4).
    #[error("invalid query syntax at {:?}: {}", span, near.as_deref().unwrap_or(""))]
    InvalidQuery {
        /// `[offset, length]` into the query string, when known.
        span: Option<[u32; 2]>,
        /// A short excerpt of the offending text, for display.
        near: Option<String>,
    },

    /// A well-formed parameter carried a wrong value.
    ///
    /// Example: a `root_id` drawn from a different snapshot, or a protocol
    /// version the server does not speak. Not retryable unchanged.
    #[error("invalid argument: {0}")]
    InvalidArgument(String),

    /// A bug.
    ///
    /// The catch-all for something that should not happen. Not retryable — it
    /// will happen again. The message should carry enough context to reproduce.
    #[error("internal error: {0}")]
    Internal(String),
}

impl IntrospectionError {
    /// The stable wire code for this error, matching `docs/protocol.md` §6.
    ///
    /// This is the string the transport shell writes into
    /// `error.code`. It is a stable contract — a client matches on it — so do
    /// not change a returned string without a protocol version bump.
    pub fn code(&self) -> &'static str {
        match self {
            Self::BackendUnavailable(_) => "BackendUnavailable",
            Self::PermissionDenied(_) => "PermissionDenied",
            Self::Timeout(_) => "Timeout",
            Self::UnsupportedPlatform(_) => "UnsupportedPlatform",
            Self::BudgetExceeded(_) => "BudgetExceeded",
            Self::ElementStale(_) => "ElementStale",
            Self::InvalidQuery { .. } => "InvalidQuery",
            Self::InvalidArgument(_) => "InvalidArgument",
            Self::Internal(_) => "Internal",
        }
    }

    /// Whether retrying the same call could plausibly succeed.
    ///
    /// A **hint, not a policy** — the caller decides (protocol §6). It exists so
    /// a sensible caller does not have to hard-code a code-to-retry mapping.
    pub fn retryable(&self) -> bool {
        match self {
            Self::BackendUnavailable(_)
            | Self::Timeout(_)
            | Self::BudgetExceeded(_)
            | Self::ElementStale(_) => true,
            Self::PermissionDenied(_)
            | Self::UnsupportedPlatform(_)
            | Self::InvalidQuery { .. }
            | Self::InvalidArgument(_)
            | Self::Internal(_) => false,
        }
    }
}

#[cfg(test)]
// `assert!`/`assert_eq!`/`panic!` are the point of a test, but the workspace
// sets `clippy::panic` to `warn` and it does not exempt test modules. Allow it
// here only — production code above still has to stay panic-free.
#[allow(clippy::panic)]
mod tests {
    use super::*;

    /// Every protocol §6 code has exactly one variant, and the code string is
    /// stable. This is the contract the transport shell serializes.
    #[test]
    fn codes_match_protocol_section_6() {
        let cases: &[(IntrospectionError, &str, bool)] = &[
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

        assert_eq!(cases.len(), 9, "nine protocol codes expected");
        for (err, code, retryable) in cases {
            assert_eq!(err.code(), *code, "wrong code for {err:?}");
            assert_eq!(err.retryable(), *retryable, "wrong retryable for {code}");
        }
    }

    /// Codes are unique — two variants must not collide on the wire.
    #[test]
    fn codes_are_unique() {
        let all = [
            IntrospectionError::BackendUnavailable(String::new()),
            IntrospectionError::PermissionDenied(String::new()),
            IntrospectionError::Timeout(String::new()),
            IntrospectionError::UnsupportedPlatform(String::new()),
            IntrospectionError::BudgetExceeded(String::new()),
            IntrospectionError::ElementStale(String::new()),
            IntrospectionError::InvalidQuery {
                span: None,
                near: None,
            },
            IntrospectionError::InvalidArgument(String::new()),
            IntrospectionError::Internal(String::new()),
        ];
        let mut seen = std::collections::HashSet::new();
        for err in &all {
            assert!(seen.insert(err.code()), "duplicate code {}", err.code());
        }
    }

    /// `InvalidQuery` carries its detail (protocol §6 `span` / `near`).
    #[test]
    fn invalid_query_carries_span_and_near() {
        let err = IntrospectionError::InvalidQuery {
            span: Some([7, 4]),
            near: Some("buton[name=]".to_string()),
        };
        match err {
            IntrospectionError::InvalidQuery { span, near } => {
                assert_eq!(span, Some([7, 4]));
                assert_eq!(near.as_deref(), Some("buton[name=]"));
            }
            other => panic!("expected InvalidQuery, got {other:?}"),
        }
    }
}
