//! Normalization logic mapping raw roles and raw nodes into canonical types.

use node_arena::{NodeArena, RawNode};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use ui_introspection_role::Role;

use crate::tables::{linux, macos, windows};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    Linux,
    MacOs,
    Windows,
}

impl Platform {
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedRoleResult {
    pub role: Role,
    pub was_recognized: bool,
    pub raw_role: String,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct NormalizedNode {
    pub id: String,

    pub role: Role,

    pub name: Option<String>,

    pub bounds: Option<[f64; 4]>,

    pub enabled: Option<bool>,

    pub focused: Option<bool>,

    pub checked: Option<bool>,

    pub selected: Option<bool>,

    pub expanded: Option<bool>,

    pub visible: Option<bool>,
}

pub struct Normalizer;

impl Normalizer {
    pub fn normalize_role(raw_role: &str, platform: Platform) -> Role {
        Self::normalize_role_detailed(raw_role, platform).role
    }

    pub fn normalize_role_detailed(raw_role: &str, platform: Platform) -> NormalizedRoleResult {
        let trimmed = raw_role.trim();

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

        if let Ok(role) = trimmed.parse::<Role>() {
            return NormalizedRoleResult {
                role,
                was_recognized: true,
                raw_role: raw_role.to_string(),
            };
        }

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

    pub fn normalize_arena(
        arena: &NodeArena<RawNode>,
        platform: Platform,
    ) -> NodeArena<NormalizedNode> {
        arena.map(|raw| Self::normalize_raw_node(raw, platform))
    }
}
