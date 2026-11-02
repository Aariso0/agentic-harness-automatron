//! `normalizer` — OS-specific accessibility role mapping to unified `Role` enum.
//!
//! Enforces Requirement R3: Every OS-specific role maps to exactly one member of
//! the unified `Role` enum, and unrecognized roles map to `Role::Generic` with a
//! warning and are never dropped.

pub mod normalizer;
pub mod tables;

pub use normalizer::{NormalizedNode, NormalizedRoleResult, Normalizer, Platform};
pub use ui_introspection_role::Role;
