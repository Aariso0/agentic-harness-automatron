//! Normalization logic mapping raw roles and raw nodes into canonical types.

use node_arena::{NodeArena, RawNode};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use ui_introspection_role::Role;

use crate::tables::{linux, macos, windows};

/// Target platform for role normalization tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    Linux,
    MacOs,
    Windows,
}

impl Platform {
    /// Detects the host compilation platform automatically.
    pub const fn current() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            Self::Linux
        }
    }
}

/// Detailed outcome of a role normalization lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedRoleResult {
    /// The mapped canonical `Role`.
    pub role: Role,
    /// Whether the role was explicitly recognized in the platform tables.
    pub was_recognized: bool,
    /// The original raw role string.
    pub raw_role: String,
}

/// A normalized UI node with canonical `Role`.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct NormalizedNode {
    /// Original platform identifier or path.
    pub id: String,

    /// Normalized canonical role.
    pub role: Role,

    /// Accessible name/label, if reported.
    pub name: Option<String>,

    /// Bounding rectangle `[x, y, width, height]`.
    pub bounds: Option<[f64; 4]>,

    /// Enabled interactive state flag.
    pub enabled: Option<bool>,

    /// Focused state flag.
    pub focused: Option<bool>,

    /// Checked state flag.
    pub checked: Option<bool>,

    /// Selected state flag.
    pub selected: Option<bool>,

    /// Expanded state flag.
    pub expanded: Option<bool>,

    /// Visible-in-current-screen-state flag. `None` means unreported.
    pub visible: Option<bool>,
}

/// Normalizer engine enforcing Requirement R3 (No Silent Omission).
pub struct Normalizer;

impl Normalizer {
    /// Maps a raw role string to the canonical `Role` enum.
    ///
    /// # Requirement R3 (No Silent Omission)
    /// - **R3.1:** Maps raw OS role to unified `Role`.
    /// - **R3.2 / R3.3:** If unrecognized, maps to `Role::Generic` (never dropped).
    pub fn normalize_role(raw_role: &str, platform: Platform) -> Role {
        Self::normalize_role_detailed(raw_role, platform).role
    }

    /// Performs role normalization returning whether the role was recognized or fell back to `Role::Generic`.
    pub fn normalize_role_detailed(raw_role: &str, platform: Platform) -> NormalizedRoleResult {
        let trimmed = raw_role.trim();

        // 1. Try platform-specific table
        let table_match = match platform {
            Platform::Linux => linux::map_linux_role(trimmed),
            Platform::MacOs => macos::map_macos_role(trimmed),
            Platform::Windows => windows::map_windows_role(trimmed),
        };

        if let Some(role) = table_match {
            return NormalizedRoleResult {
                role,
                was_recognized: true,
                raw_role: raw_role.to_string(),
            };
        }

        // 2. Try canonical string match (e.g. if input is already "button" or "text_field")
        if let Ok(role) = trimmed.parse::<Role>() {
            return NormalizedRoleResult {
                role,
                was_recognized: true,
                raw_role: raw_role.to_string(),
            };
        }

        // 3. Fallback: Requirement R3.2 - map unrecognized to Role::Generic, emit warning, never drop
        eprintln!(
            "warning: unrecognized {:?} role '{}', mapping to Role::Generic",
            platform, raw_role
        );

        NormalizedRoleResult {
            role: Role::Generic,
            was_recognized: false,
            raw_role: raw_role.to_string(),
        }
    }

    /// Normalizes a `RawNode` into a `NormalizedNode`.
    pub fn normalize_raw_node(raw: &RawNode, platform: Platform) -> NormalizedNode {
        let role = Self::normalize_role(&raw.role, platform);
        NormalizedNode {
            id: raw.id.clone(),
            role,
            name: raw.name.clone(),
            bounds: raw.bounds,
            enabled: raw.enabled,
            focused: raw.focused,
            checked: raw.checked,
            selected: raw.selected,
            expanded: raw.expanded,
            visible: raw.visible,
        }
    }

    /// Normalizes all nodes stored in a `NodeArena<RawNode>`, returning a new `NodeArena<NormalizedNode>`
    /// with preserved topology and indexing.
    pub fn normalize_arena(
        arena: &NodeArena<RawNode>,
        platform: Platform,
    ) -> NodeArena<NormalizedNode> {
        arena.map(|raw| Self::normalize_raw_node(raw, platform))
    }
}
