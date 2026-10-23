//! Unified `Role` enum matching `docs/schema.md` §3.
//!
//! A closed vocabulary of 35 normalized UI roles. Every host platform
//! accessibility role maps into one of these variants.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Unified, platform-neutral accessibility role.
///
/// Contains exactly 35 closed-vocabulary roles defined in `docs/schema.md` §3.
/// `Generic` represents an unrecognized or neutral role and is never dropped.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Button,
    Link,
    TextField,
    Checkbox,
    RadioButton,
    ComboBox,
    ListItem,
    MenuItem,
    Tab,
    Slider,
    SpinButton,
    Switch,
    TreeItem,
    Cell,
    Row,
    Window,
    Dialog,
    Menu,
    Toolbar,
    List,
    Tree,
    Table,
    ScrollBar,
    ProgressBar,
    Image,
    StaticText,
    Heading,
    Separator,
    Group,
    Pane,
    Application,
    Document,
    ScrollView,
    Indicator,
    #[default]
    Generic,
}

impl Role {
    /// Returns the canonical snake_case string representation for the wire format.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::Link => "link",
            Self::TextField => "text_field",
            Self::Checkbox => "checkbox",
            Self::RadioButton => "radio_button",
            Self::ComboBox => "combo_box",
            Self::ListItem => "list_item",
            Self::MenuItem => "menu_item",
            Self::Tab => "tab",
            Self::Slider => "slider",
            Self::SpinButton => "spin_button",
            Self::Switch => "switch",
            Self::TreeItem => "tree_item",
            Self::Cell => "cell",
            Self::Row => "row",
            Self::Window => "window",
            Self::Dialog => "dialog",
            Self::Menu => "menu",
            Self::Toolbar => "toolbar",
            Self::List => "list",
            Self::Tree => "tree",
            Self::Table => "table",
            Self::ScrollBar => "scroll_bar",
            Self::ProgressBar => "progress_bar",
            Self::Image => "image",
            Self::StaticText => "static_text",
            Self::Heading => "heading",
            Self::Separator => "separator",
            Self::Group => "group",
            Self::Pane => "pane",
            Self::Application => "application",
            Self::Document => "document",
            Self::ScrollView => "scroll_view",
            Self::Indicator => "indicator",
            Self::Generic => "generic",
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Error returned when a role name does not match any recognized string.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown role '{0}'")]
pub struct UnknownRoleError(pub String);

impl FromStr for Role {
    type Err = UnknownRoleError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "button" => Ok(Self::Button),
            "link" => Ok(Self::Link),
            "text_field" => Ok(Self::TextField),
            "checkbox" => Ok(Self::Checkbox),
            "radio_button" => Ok(Self::RadioButton),
            "combo_box" => Ok(Self::ComboBox),
            "list_item" => Ok(Self::ListItem),
            "menu_item" => Ok(Self::MenuItem),
            "tab" => Ok(Self::Tab),
            "slider" => Ok(Self::Slider),
            "spin_button" => Ok(Self::SpinButton),
            "switch" => Ok(Self::Switch),
            "tree_item" => Ok(Self::TreeItem),
            "cell" => Ok(Self::Cell),
            "row" => Ok(Self::Row),
            "window" => Ok(Self::Window),
            "dialog" => Ok(Self::Dialog),
            "menu" => Ok(Self::Menu),
            "toolbar" => Ok(Self::Toolbar),
            "list" => Ok(Self::List),
            "tree" => Ok(Self::Tree),
            "table" => Ok(Self::Table),
            "scroll_bar" => Ok(Self::ScrollBar),
            "progress_bar" => Ok(Self::ProgressBar),
            "image" => Ok(Self::Image),
            "static_text" => Ok(Self::StaticText),
            "heading" => Ok(Self::Heading),
            "separator" => Ok(Self::Separator),
            "group" => Ok(Self::Group),
            "pane" => Ok(Self::Pane),
            "application" => Ok(Self::Application),
            "document" => Ok(Self::Document),
            "scroll_view" => Ok(Self::ScrollView),
            "indicator" => Ok(Self::Indicator),
            "generic" => Ok(Self::Generic),
            other => Err(UnknownRoleError(other.to_owned())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_ROLES: &[(&str, Role)] = &[
        ("button", Role::Button),
        ("link", Role::Link),
        ("text_field", Role::TextField),
        ("checkbox", Role::Checkbox),
        ("radio_button", Role::RadioButton),
        ("combo_box", Role::ComboBox),
        ("list_item", Role::ListItem),
        ("menu_item", Role::MenuItem),
        ("tab", Role::Tab),
        ("slider", Role::Slider),
        ("spin_button", Role::SpinButton),
        ("switch", Role::Switch),
        ("tree_item", Role::TreeItem),
        ("cell", Role::Cell),
        ("row", Role::Row),
        ("window", Role::Window),
        ("dialog", Role::Dialog),
        ("menu", Role::Menu),
        ("toolbar", Role::Toolbar),
        ("list", Role::List),
        ("tree", Role::Tree),
        ("table", Role::Table),
        ("scroll_bar", Role::ScrollBar),
        ("progress_bar", Role::ProgressBar),
        ("image", Role::Image),
        ("static_text", Role::StaticText),
        ("heading", Role::Heading),
        ("separator", Role::Separator),
        ("group", Role::Group),
        ("pane", Role::Pane),
        ("application", Role::Application),
        ("document", Role::Document),
        ("scroll_view", Role::ScrollView),
        ("indicator", Role::Indicator),
        ("generic", Role::Generic),
    ];

    #[test]
    fn exact_35_roles_wire_serialization() {
        assert_eq!(ALL_ROLES.len(), 35);

        for (expected_str, role) in ALL_ROLES {
            assert_eq!(role.as_str(), *expected_str);

            let json = serde_json::to_string(role).unwrap();
            assert_eq!(json, format!("\"{}\"", expected_str));

            let deserialized: Role = serde_json::from_str(&json).unwrap();
            assert_eq!(*role, deserialized);

            let parsed: Role = expected_str.parse().unwrap();
            assert_eq!(*role, parsed);
        }
    }
}
