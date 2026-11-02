//! Re-export of the shared [`Role`] vocabulary.
//!
//! `Role` lives in the `ui-introspection-role` leaf crate so both the core and
//! the normalizer can depend on it without the normalizer depending on the
//! core. Everything that imported `ui_introspection::Role` keeps working.

pub use ui_introspection_role::{Role, UnknownRoleError};
