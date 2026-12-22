//! Unified typed errors for the ui-introspection pipeline — the **error-system**
//! module.
//!
//! One error vocabulary, shared by the core crate and every backend crate, so a
//! failure is always a distinct, typed value rather than an empty result. See
//! `docs/adr/README.md` D7 ("typed errors, never empty results") and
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

#[derive(Debug, Error)]
pub enum IntrospectionError {
    #[error("the accessibility layer is unavailable: {0}")]
    BackendUnavailable(String),

    #[error("permission denied: {0}")]
    PermissionDenied(String),

    #[error("backend call exceeded the deadline: {0}")]
    Timeout(String),

    #[error("unsupported platform: {0}")]
    UnsupportedPlatform(String),

    #[error("budget exceeded: {0}")]
    BudgetExceeded(String),

    #[error("element is stale or no longer exists: {0}")]
    ElementStale(String),

    #[error("invalid query syntax at {:?}: {}", span, near.as_deref().unwrap_or(""))]
    InvalidQuery {
        span: Option<[u32; 2]>,
        near: Option<String>,
    },

    #[error("invalid argument: {0}")]
    InvalidArgument(String),

    #[error("internal error: {0}")]
    Internal(String),
}

impl IntrospectionError {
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
#[allow(clippy::panic)]
mod tests {
    use super::*;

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
