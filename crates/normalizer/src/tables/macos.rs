//! macOS Accessibility (AXUIElement) role mapping table.

use ui_introspection_role::Role;

/// Maps a macOS AXRole string to a canonical `Role`.
pub fn map_macos_role(role: &str) -> Option<Role> {
    let clean = role.trim();
    // Allow matching both "AXButton" and "Button"
    let normalized = clean
        .strip_prefix("AX")
        .unwrap_or(clean)
        .to_ascii_lowercase();

    match normalized.as_str() {
        "button" => Some(Role::Button),
        "link" => Some(Role::Link),
        "textfield" | "textarea" | "securetextfield" | "searchfield" => Some(Role::TextField),
        "checkbox" => Some(Role::Checkbox),
        "radiobutton" => Some(Role::RadioButton),
        "popupbutton" | "combobox" => Some(Role::ComboBox),
        "row" => Some(Role::Row),
        "cell" => Some(Role::Cell),
        "listitem" => Some(Role::ListItem),
        "menuitem" | "menubutton" => Some(Role::MenuItem),
        "tab" | "tabgroup" => Some(Role::Tab),
        "slider" => Some(Role::Slider),
        "stepper" | "incrementor" => Some(Role::SpinButton),
        "switch" => Some(Role::Switch),
        "outline" | "browser" => Some(Role::Tree),
        "outlinerow" => Some(Role::TreeItem),
        "window" => Some(Role::Window),
        "sheet" | "dialog" => Some(Role::Dialog),
        "menu" | "menubar" => Some(Role::Menu),
        "toolbar" => Some(Role::Toolbar),
        "list" => Some(Role::List),
        "table" => Some(Role::Table),
        "scrollbar" => Some(Role::ScrollBar),
        "progressindicator" => Some(Role::ProgressBar),
        "image" => Some(Role::Image),
        "statictext" => Some(Role::StaticText),
        "heading" => Some(Role::Heading),
        "splitter" => Some(Role::Separator),
        "group" | "radiogroup" | "splitgroup" => Some(Role::Group),
        "scrollarea" => Some(Role::ScrollView),
        "application" => Some(Role::Application),
        "document" | "webarea" => Some(Role::Document),
        "valueindicator" | "busyindicator" => Some(Role::Indicator),
        "pane" | "drawer" => Some(Role::Pane),
        _ => None,
    }
}
