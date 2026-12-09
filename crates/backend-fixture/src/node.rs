use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Debug)]
pub struct FixtureNode {
    pub id: String,
    pub role: String,
    pub name: Option<String>,
    pub bounds: Option<Rect>,

    pub enabled: Option<bool>,
    pub focused: Option<bool>,
    pub checked: Option<bool>,
    pub selected: Option<bool>,
    pub expanded: Option<bool>,
    pub visible: Option<bool>,

    pub children: Vec<Arc<RwLock<FixtureNode>>>,
}

impl FixtureNode {
    pub fn new(
        id: impl Into<String>,
        role: impl Into<String>,
        name: Option<String>,
        bounds: Option<Rect>,
    ) -> Self {
        Self {
            id: id.into(),
            role: role.into(),
            name,
            bounds,
            enabled: None,
            focused: None,
            checked: None,
            selected: None,
            expanded: None,
            visible: None,
            children: Vec::new(),
        }
    }

    pub fn with_enabled(mut self, enabled: Option<bool>) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn with_focused(mut self, focused: Option<bool>) -> Self {
        self.focused = focused;
        self
    }

    pub fn with_checked(mut self, checked: Option<bool>) -> Self {
        self.checked = checked;
        self
    }

    pub fn with_selected(mut self, selected: Option<bool>) -> Self {
        self.selected = selected;
        self
    }

    pub fn with_expanded(mut self, expanded: Option<bool>) -> Self {
        self.expanded = expanded;
        self
    }

    pub fn with_visible(mut self, visible: Option<bool>) -> Self {
        self.visible = visible;
        self
    }

    pub fn add_child(&mut self, child: FixtureNode) -> Arc<RwLock<FixtureNode>> {
        let child_ref = Arc::new(RwLock::new(child));
        self.children.push(Arc::clone(&child_ref));
        child_ref
    }
}
