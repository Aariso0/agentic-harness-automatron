//! `node-arena` — Contiguous flat storage and index-based addressing for UI trees.
//!
//! Provides [`NodeArena`], [`ArenaNode`], [`RawNode`], and [`ArenaError`].

pub mod arena;
pub mod node;

pub use arena::{Ancestors, ArenaError, NodeArena};
pub use node::{ArenaNode, RawNode};
