//! Windows UI Automation control type mapping table.

use ui_introspection_role::Role;

/// Maps a Windows UIA ControlType name or constant to a canonical `Role`.
pub fn map_windows_role(role: &str) -> Option<Role> {
    let clean = role.trim();
    // Allow matching both "UIA_ButtonControlTypeId" and "Button" or control type numbers
    let stripped = clean
        .strip_prefix("UIA_")
        .unwrap_or(clean)
        .strip_suffix("ControlTypeId")
        .unwrap_or(clean);

    let normalized = stripped.to_ascii_lowercase();

    match normalized.as_str() {
        "button" | "50000" => Some(Role::Button),
        "hyperlink" | "link" | "50005" => Some(Role::Link),
        "edit" | "50004" => Some(Role::TextField),
        "checkbox" | "check_box" | "50002" => Some(Role::Checkbox),
        "radiobutton" | "radio_button" | "50013" => Some(Role::RadioButton),
        "combobox" | "combo_box" | "50003" => Some(Role::ComboBox),
        "listitem" | "list_item" | "50007" => Some(Role::ListItem),
        "menuitem" | "menu_item" | "50011" => Some(Role::MenuItem),
        "tabitem" | "tab_item" | "tab" | "50019" => Some(Role::Tab),
        "slider" | "50015" => Some(Role::Slider),
        "spinner" | "50016" => Some(Role::SpinButton),
        "treeitem" | "tree_item" | "50024" => Some(Role::TreeItem),
        "dataitem" | "data_item" | "cell" | "50029" => Some(Role::Cell),
        "row" => Some(Role::Row),
        "window" | "50032" => Some(Role::Window),
        "menu" | "50009" | "menubar" | "50010" => Some(Role::Menu),
        "toolbar" | "tool_bar" | "appbar" | "50021" | "50040" => Some(Role::Toolbar),
        "list" | "50008" => Some(Role::List),
        "tree" | "50023" => Some(Role::Tree),
        "table" | "50028" => Some(Role::Table),
        "scrollbar" | "scroll_bar" | "50014" => Some(Role::ScrollBar),
        "progressbar" | "progress_bar" | "50012" => Some(Role::ProgressBar),
        "image" | "50006" => Some(Role::Image),
        "text" | "50020" => Some(Role::StaticText),
        "header" | "50034" | "headeritem" | "50035" => Some(Role::Heading),
        "separator" | "50038" => Some(Role::Separator),
        "group" | "50026" | "titlebar" | "50037" => Some(Role::Group),
        "pane" | "50033" => Some(Role::Pane),
        "document" | "50030" => Some(Role::Document),
        "semanticzoom" | "50039" => Some(Role::ScrollView),
        "custom" | "50025" => Some(Role::Generic),
        _ => None,
    }
}
