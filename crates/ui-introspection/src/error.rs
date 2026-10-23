//! The core crate's view of the shared error vocabulary — the **error-system**
//! module.
//!
//! [`IntrospectionError`] itself lives in the leaf crate `ui-introspection-error`
//! so that every backend crate can speak it without depending on the core. This
//! module re-exports it and adds the conversions from the core's own, more
//! specific error types.
//!
//! See `docs/decisions.md` D7 ("typed errors, never empty results"),
//! `docs/requirements.md` R5, and `docs/protocol.md` §6 for the wire codes.

pub use ui_introspection_error::IntrospectionError;

use crate::encode::EncodeError;
use crate::tree::AddressError;

/// An address could not be parsed or synthesized.
///
/// Address failures are a caller/programming fault — a malformed id or a tree
/// that was never addressed — so they surface as [`IntrospectionError::Internal`]
/// with the original detail preserved. They are not retryable: the same input
/// fails identically.
impl From<AddressError> for IntrospectionError {
    fn from(err: AddressError) -> Self {
        IntrospectionError::Internal(format!("address error: {err}"))
    }
}

/// The encoder was handed a tree it could not serialize.
///
/// The only current cause is an unaddressed node, which is a programming fault
/// (addressing is a precondition, R6.1). Surfaced as
/// [`IntrospectionError::Internal`]; not retryable.
impl From<EncodeError> for IntrospectionError {
    fn from(err: EncodeError) -> Self {
        IntrospectionError::Internal(format!("encode error: {err}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::StructuralPath;
    use std::str::FromStr;

    #[test]
    fn address_error_converts_to_internal() {
        let err = AddressError::EmptyNodeId;
        let converted: IntrospectionError = err.into();
        assert_eq!(converted.code(), "Internal");
        assert!(!converted.retryable());
    }

    #[test]
    fn encode_error_converts_to_internal() {
        let err = EncodeError::MissingNodeId;
        let converted: IntrospectionError = err.into();
        assert_eq!(converted.code(), "Internal");
    }

    #[test]
    fn address_parse_failure_converts_without_loss() {
        // An empty segment is a parse error on `StructuralPath`.
        let err = StructuralPath::from_str("0..1").unwrap_err();
        let converted: IntrospectionError = err.into();
        assert!(converted.to_string().contains("address error"));
    }
}
