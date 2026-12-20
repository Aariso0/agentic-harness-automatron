//! The core crate's view of the shared error vocabulary — the **error-system**
//! module.
//!
//! [`IntrospectionError`] itself lives in the leaf crate `ui-introspection-error`
//! so that every backend crate can speak it without depending on the core. This
//! module re-exports it and adds the conversions from the core's own, more
//! specific error types.
//!
//! See `docs/adr/README.md` D7 ("typed errors, never empty results"),
//! `docs/requirements.md` R5, and `docs/api/protocol.md` §6 for the wire codes.

pub use ui_introspection_error::IntrospectionError;

use crate::encode::EncodeError;
use crate::tree::AddressError;

impl From<AddressError> for IntrospectionError {
    fn from(err: AddressError) -> Self {
        IntrospectionError::Internal(format!("address error: {err}"))
    }
}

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
        let err = StructuralPath::from_str("0..1").unwrap_err();
        let converted: IntrospectionError = err.into();
        assert!(converted.to_string().contains("address error"));
    }
}
