//! `ui-introspection` — structured UI tree extraction. **The core crate.**
//!
//! Turns the host OS accessibility layer into a structured, hierarchical
//! snapshot of what is rendered on screen: the **spanning tree**. Exposed over
//! two operations:
//!
//! - `get_ui_tree`    — full or partial tree. Expensive, rare.
//! - `find_element`   — targeted lookup. Cheap, and ~90% of all calls.
//!
//! # This crate is read-only
//!
//! There is **no** method here that clicks, types, moves a pointer, or sends a
//! key — not behind a feature flag, not "for internal use." Input injection
//! belongs to a separate component that owns action sequencing and an emergency
//! stop. An action issued from the read path sits outside that stop's queue, so
//! the stop would not stop it. See `docs/decisions.md` D1.
//!
//! # No I/O
//!
//! This crate depends on `serde`, `serde_json`, and `thiserror`, and nothing
//! else. No transport, no socket, no CLI, no filesystem. That is what makes
//! every stage testable with no display and no network — see D9.
//!
//! # The two rules everything else follows from
//!
//! 1. **A typed error is never an empty result.** "Extraction failed" and "there
//!    is nothing there" must never be distinguishable to a caller.
//! 2. **Truncation is never silent.** A partial tree always says so, via
//!    `WalkReport`.
//!
//! # Status
//!
//! The stubs are gone. [`Introspector`] is the facade over the whole pipeline;
//! the daemon and MCP server call it rather than re-implementing stage glue.

// Core pipeline modules
pub mod api;
pub mod cache;
pub mod encode;
pub mod error;
pub mod normalize;
pub mod tree;

// Clean re-exports of core types
pub use api::{DoctorCheck, DoctorReport, ExtractOptions, FindResult, Introspector};
pub use cache::{TreeCache, DEFAULT_TTL};
pub use encode::{encode_tree, to_json, to_writer, EncodeError};
pub use error::IntrospectionError;
pub use normalize::Role;
pub use tree::{
    verify_checkpoint, AddressError, AddressableNode, Addresser, ContentHash, CoordSpace,
    DisplayRect, NodeId, NodeState, Origin, Rect, StructuralPath, TreeNode, UITreeNode, WalkReport,
    WireNode,
};
pub use tree_walker::TreeBudget;
