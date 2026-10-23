use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use crate::node::{FixtureNode, Rect};
use backend_trait::{NodeError, UiBackend, UiNode};

pub struct FixtureBackend {
    nodes: RwLock<HashMap<String, Arc<RwLock<FixtureNode>>>>,
    root_id: String,
}

impl FixtureBackend {
    pub fn new(root_id: impl Into<String>) -> Self {
        Self {
            nodes: RwLock::new(HashMap::new()),
            root_id: root_id.into(),
        }
    }

    pub fn add_node(&self, node: Arc<RwLock<FixtureNode>>) {
        let mut map = self.nodes.write().unwrap();
        let id = node.read().unwrap().id.clone();
        map.insert(id, node);
    }
}

/// A deterministic tree used by the daemon and the end-to-end tests.
///
/// Shape (deliberately small, but it exercises every stage):
///
/// ```text
/// application "Demo Desktop"
/// └─ window "Demo Window"
///    ├─ pane (unnamed)              <- pruned, children hoisted
///    │  ├─ button "Save"
///    │  ├─ text_field "Search"
///    │  ├─ checkbox "Remember me"   (checked=false)
///    │  ├─ static_text "Welcome"
///    │  └─ image ""                 (degenerate bounds, off-screen)
///    ├─ tree "Files" (collapsed)    <- children excluded by default
///    │  └─ tree_item "report.txt"
///    └─ button "Cancel" (disabled)
/// ```
pub fn demo_tree() -> FixtureBackend {
    let backend = FixtureBackend::new("root");

    let mut root = FixtureNode::new(
        "root",
        "application",
        Some("Demo Desktop".to_string()),
        Some(Rect::new(0.0, 0.0, 1024.0, 768.0)),
    );

    let mut window = FixtureNode::new(
        "window-1",
        "window",
        Some("Demo Window".to_string()),
        Some(Rect::new(0.0, 0.0, 800.0, 600.0)),
    );

    let mut pane = FixtureNode::new("pane-1", "panel", None, None);

    let save = FixtureNode::new(
        "save",
        "push button",
        Some("Save".to_string()),
        Some(Rect::new(10.0, 10.0, 80.0, 24.0)),
    )
    .with_enabled(Some(true))
    .with_focused(Some(false));

    let search = FixtureNode::new(
        "search",
        "entry",
        Some("Search".to_string()),
        Some(Rect::new(100.0, 10.0, 200.0, 24.0)),
    )
    .with_enabled(Some(true));

    let remember = FixtureNode::new(
        "remember",
        "check box",
        Some("Remember me".to_string()),
        Some(Rect::new(10.0, 50.0, 120.0, 20.0)),
    )
    .with_checked(Some(false));

    let welcome = FixtureNode::new(
        "welcome",
        "static text",
        Some("Welcome".to_string()),
        Some(Rect::new(10.0, 90.0, 200.0, 20.0)),
    );

    let offscreen = FixtureNode::new(
        "offscreen",
        "image",
        Some(String::new()),
        Some(Rect::new(0.0, 0.0, 0.0, 0.0)),
    );

    for child in [save, search, remember, welcome, offscreen] {
        let handle = pane.add_child(child);
        backend.add_node(handle);
    }

    let files = FixtureNode::new(
        "files",
        "tree",
        Some("Files".to_string()),
        Some(Rect::new(300.0, 10.0, 160.0, 120.0)),
    )
    .with_expanded(Some(false));

    let mut files = files;
    let report = FixtureNode::new(
        "report",
        "tree item",
        Some("report.txt".to_string()),
        Some(Rect::new(300.0, 30.0, 160.0, 20.0)),
    );
    let report_handle = files.add_child(report);
    backend.add_node(report_handle);
    let files_handle = window.add_child(files);
    backend.add_node(files_handle);

    let cancel = FixtureNode::new(
        "cancel",
        "push button",
        Some("Cancel".to_string()),
        Some(Rect::new(700.0, 560.0, 80.0, 24.0)),
    )
    .with_enabled(Some(false));
    let cancel_handle = window.add_child(cancel);
    backend.add_node(cancel_handle);

    let pane_handle = window.add_child(pane);
    backend.add_node(pane_handle);

    let window_handle = root.add_child(window);
    backend.add_node(window_handle);

    backend.add_node(Arc::new(RwLock::new(root)));
    backend
}

// --- THE NEWTYPE PATTERN FIX ---
// We wrap the foreign `Arc` in a local struct so we can implement the trait!
#[derive(Clone)]
pub struct NodeHandle(pub Arc<RwLock<FixtureNode>>);

impl UiNode for NodeHandle {
    fn id(&self) -> String {
        self.0.read().unwrap().id.clone()
    }
    fn role(&self) -> String {
        self.0.read().unwrap().role.clone()
    }
    fn name(&self) -> Option<String> {
        self.0.read().unwrap().name.clone()
    }
    fn bounds(&self) -> Option<[f64; 4]> {
        self.0
            .read()
            .unwrap()
            .bounds
            .as_ref()
            .map(|r| [r.x, r.y, r.width, r.height])
    }
    fn enabled(&self) -> Option<bool> {
        self.0.read().unwrap().enabled
    }
    fn focused(&self) -> Option<bool> {
        self.0.read().unwrap().focused
    }
    fn checked(&self) -> Option<bool> {
        self.0.read().unwrap().checked
    }
    fn selected(&self) -> Option<bool> {
        self.0.read().unwrap().selected
    }
    fn expanded(&self) -> Option<bool> {
        self.0.read().unwrap().expanded
    }
    fn visible(&self) -> Option<bool> {
        self.0.read().unwrap().visible
    }
}
// -------------------------------

impl UiBackend for FixtureBackend {
    // We now yield our clean Handle instead of the raw Arc
    type Node = NodeHandle;

    fn get_node(&self, id: &str) -> Result<Self::Node, NodeError> {
        let map = self.nodes.read().unwrap();
        map.get(id)
            .cloned()
            .map(NodeHandle) // Wrap the Arc inside the handle
            .ok_or(NodeError::StaleNode)
    }

    fn get_root(&self) -> Result<Self::Node, NodeError> {
        self.get_node(&self.root_id)
    }

    fn get_child_ids(&self, id: &str) -> Result<Vec<String>, NodeError> {
        let node = self.get_node(id)?;
        // .0 accesses the raw Arc inside our NodeHandle wrapper
        let readable = node.0.read().unwrap();

        let child_ids = readable
            .children
            .iter()
            .map(|child| child.read().unwrap().id.clone())
            .collect();

        Ok(child_ids)
    }
}
