//! AT-SPI2 role mapping table for Linux.

use ui_introspection_role::Role;

/// Maps an AT-SPI2 role string to a canonical `Role`.
pub fn map_linux_role(role: &str) -> Option<Role> {
    let normalized = role.trim().to_ascii_lowercase();
    let s = normalized.as_str();

    match s {
        // Actions & Controls
        "push button" | "push-button" | "button" | "toggle button" | "toggle-button" => {
            Some(Role::Button)
        }
        "link" => Some(Role::Link),
        "entry" | "text" | "password text" | "password-text" | "editable text" => {
            Some(Role::TextField)
        }
        "check box" | "check-box" | "checkbox" => Some(Role::Checkbox),
        "radio button" | "radio-button" => Some(Role::RadioButton),
        "combo box" | "combo-box" => Some(Role::ComboBox),
        "list item" | "list-item" => Some(Role::ListItem),
        "menu item" | "menu-item" | "check menu item" | "radio menu item" | "tearoff menu item" => {
            Some(Role::MenuItem)
        }
        "page tab" | "tab" | "page-tab" => Some(Role::Tab),
        "slider" => Some(Role::Slider),
        "spin button" | "spin-button" => Some(Role::SpinButton),
        "switch" => Some(Role::Switch),
        "tree item" | "tree-item" => Some(Role::TreeItem),

        // Grid & Tabular
        "table cell" | "cell" => Some(Role::Cell),
        "table row" | "row" => Some(Role::Row),

        // Windows & Dialogs
        "frame" | "window" => Some(Role::Window),
        "dialog" | "alert" | "color chooser" | "file chooser" => Some(Role::Dialog),

        // Menus & Bars
        "menu" | "popup menu" | "menu bar" => Some(Role::Menu),
        "tool bar" | "toolbar" => Some(Role::Toolbar),
        "status bar" | "statusbar" => Some(Role::Indicator),

        // Collections
        "list" => Some(Role::List),
        "tree" | "tree table" => Some(Role::Tree),
        "table" => Some(Role::Table),

        // Scrolling & Progress
        "scroll bar" | "scroll-bar" => Some(Role::ScrollBar),
        "progress bar" | "progress-bar" => Some(Role::ProgressBar),
        "scroll pane" | "scroll-pane" | "viewport" => Some(Role::ScrollView),

        // Visuals & Content
        "image" | "icon" | "canvas" => Some(Role::Image),
        "label" | "static" | "static text" | "caption" => Some(Role::StaticText),
        "heading" | "header" | "page tab list" => Some(Role::Heading),
        "separator" => Some(Role::Separator),

        // Structural Containers
        "panel" | "pane" | "filler" | "glass pane" | "layered pane" => Some(Role::Pane),
        "grouping" | "section" | "form" | "radio group" => Some(Role::Group),
        "application" => Some(Role::Application),
        "document text" | "document frame" | "document web" | "document" => Some(Role::Document),
        "indicator" | "notification" | "tool tip" | "tooltip" => Some(Role::Indicator),

        _ => None,
    }
}
