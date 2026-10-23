use node_arena::{NodeArena, RawNode};
use normalizer::{Normalizer, Platform, Role};

#[test]
fn test_linux_role_mappings() {
    assert_eq!(
        Normalizer::normalize_role("push button", Platform::Linux),
        Role::Button
    );
    assert_eq!(
        Normalizer::normalize_role("entry", Platform::Linux),
        Role::TextField
    );
    assert_eq!(
        Normalizer::normalize_role("check box", Platform::Linux),
        Role::Checkbox
    );
    assert_eq!(
        Normalizer::normalize_role("radio button", Platform::Linux),
        Role::RadioButton
    );
    assert_eq!(
        Normalizer::normalize_role("page tab", Platform::Linux),
        Role::Tab
    );
    assert_eq!(
        Normalizer::normalize_role("frame", Platform::Linux),
        Role::Window
    );
    assert_eq!(
        Normalizer::normalize_role("panel", Platform::Linux),
        Role::Pane
    );
    assert_eq!(
        Normalizer::normalize_role("scroll pane", Platform::Linux),
        Role::ScrollView
    );
}

#[test]
fn test_macos_role_mappings() {
    assert_eq!(
        Normalizer::normalize_role("AXButton", Platform::MacOs),
        Role::Button
    );
    assert_eq!(
        Normalizer::normalize_role("AXTextField", Platform::MacOs),
        Role::TextField
    );
    assert_eq!(
        Normalizer::normalize_role("AXSecureTextField", Platform::MacOs),
        Role::TextField
    );
    assert_eq!(
        Normalizer::normalize_role("AXCheckBox", Platform::MacOs),
        Role::Checkbox
    );
    assert_eq!(
        Normalizer::normalize_role("AXWindow", Platform::MacOs),
        Role::Window
    );
    assert_eq!(
        Normalizer::normalize_role("AXScrollArea", Platform::MacOs),
        Role::ScrollView
    );
    assert_eq!(
        Normalizer::normalize_role("AXOutline", Platform::MacOs),
        Role::Tree
    );
}

#[test]
fn test_windows_role_mappings() {
    assert_eq!(
        Normalizer::normalize_role("Button", Platform::Windows),
        Role::Button
    );
    assert_eq!(
        Normalizer::normalize_role("UIA_ButtonControlTypeId", Platform::Windows),
        Role::Button
    );
    assert_eq!(
        Normalizer::normalize_role("50000", Platform::Windows),
        Role::Button
    );
    assert_eq!(
        Normalizer::normalize_role("Edit", Platform::Windows),
        Role::TextField
    );
    assert_eq!(
        Normalizer::normalize_role("50004", Platform::Windows),
        Role::TextField
    );
    assert_eq!(
        Normalizer::normalize_role("Window", Platform::Windows),
        Role::Window
    );
    assert_eq!(
        Normalizer::normalize_role("Hyperlink", Platform::Windows),
        Role::Link
    );
}

#[test]
fn test_r3_no_silent_omission_unrecognized_role() {
    // R3.2 / R3.3: Unrecognized role maps to Role::Generic, never dropped, and flags unrecognized
    let result = Normalizer::normalize_role_detailed("CustomUnknownWidgetRole42", Platform::Linux);
    assert_eq!(result.role, Role::Generic);
    assert!(!result.was_recognized);
    assert_eq!(result.raw_role, "CustomUnknownWidgetRole42");
}

#[test]
fn test_arena_normalization() {
    let mut arena = NodeArena::new();
    let root_raw = RawNode::new("1", "AXWindow");
    let child1_raw = RawNode::new("2", "AXButton");
    let child2_raw = RawNode::new("3", "UnrecognizedCustomWidget");

    let r = arena.alloc("1", root_raw, None).unwrap();
    let c1 = arena.alloc("2", child1_raw, Some(r)).unwrap();
    let c2 = arena.alloc("3", child2_raw, Some(r)).unwrap();

    let normalized_arena = Normalizer::normalize_arena(&arena, Platform::MacOs);

    assert_eq!(normalized_arena.len(), 3);
    assert_eq!(normalized_arena.get(r).unwrap().data.role, Role::Window);
    assert_eq!(normalized_arena.get(c1).unwrap().data.role, Role::Button);
    // Node is NOT dropped, mapped to Role::Generic
    assert_eq!(normalized_arena.get(c2).unwrap().data.role, Role::Generic);

    // Topological relationships preserved in normalized arena
    assert_eq!(normalized_arena.children_of(r).unwrap(), &[c1, c2]);
    assert_eq!(normalized_arena.parent_of(c1).unwrap(), Some(r));
}
