use std::fmt;
use thiserror::Error;
use ui_introspection_error::IntrospectionError;

#[derive(Debug, Error)]
pub enum NodeError {
    #[error("The requested node is stale or no longer exists")]
    StaleNode,
    #[error("Underlying platform error: {0}")]
    Platform(String),
}

pub trait UiNode {
    fn id(&self) -> String;
    fn role(&self) -> String;
    fn name(&self) -> Option<String>;

    fn bounds(&self) -> Option<[f64; 4]> {
        None
    }
    fn enabled(&self) -> Option<bool> {
        None
    }
    fn focused(&self) -> Option<bool> {
        None
    }
    fn checked(&self) -> Option<bool> {
        None
    }
    fn selected(&self) -> Option<bool> {
        None
    }
    fn expanded(&self) -> Option<bool> {
        None
    }
    fn visible(&self) -> Option<bool> {
        None
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeSnapshot {
    pub id: String,
    pub role: String,
    pub name: Option<String>,
    pub bounds: Option<[f64; 4]>,
    pub enabled: Option<bool>,
    pub focused: Option<bool>,
    pub checked: Option<bool>,
    pub selected: Option<bool>,
    pub expanded: Option<bool>,
    pub visible: Option<bool>,
}

impl NodeSnapshot {
    pub fn from_node<N: UiNode + ?Sized>(node: &N) -> Self {
        Self {
            id: node.id(),
            role: node.role(),
            name: node.name(),
            bounds: node.bounds(),
            enabled: node.enabled(),
            focused: node.focused(),
            checked: node.checked(),
            selected: node.selected(),
            expanded: node.expanded(),
            visible: node.visible(),
        }
    }
}

impl UiNode for NodeSnapshot {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn role(&self) -> String {
        self.role.clone()
    }
    fn name(&self) -> Option<String> {
        self.name.clone()
    }
    fn bounds(&self) -> Option<[f64; 4]> {
        self.bounds
    }
    fn enabled(&self) -> Option<bool> {
        self.enabled
    }
    fn focused(&self) -> Option<bool> {
        self.focused
    }
    fn checked(&self) -> Option<bool> {
        self.checked
    }
    fn selected(&self) -> Option<bool> {
        self.selected
    }
    fn expanded(&self) -> Option<bool> {
        self.expanded
    }
    fn visible(&self) -> Option<bool> {
        self.visible
    }
}

impl From<NodeError> for IntrospectionError {
    fn from(err: NodeError) -> Self {
        match err {
            NodeError::StaleNode => IntrospectionError::ElementStale(err.to_string()),
            NodeError::Platform(_) => IntrospectionError::BackendUnavailable(err.to_string()),
        }
    }
}

pub trait UiBackend {
    type Node: UiNode;

    fn get_node(&self, id: &str) -> Result<Self::Node, NodeError>;
    fn get_root(&self) -> Result<Self::Node, NodeError>;
    fn get_child_ids(&self, id: &str) -> Result<Vec<String>, NodeError>;
}

pub trait DynUiBackend: Send + Sync {
    fn get_node_snapshot(&self, id: &str) -> Result<NodeSnapshot, NodeError>;
    fn get_root_snapshot(&self) -> Result<NodeSnapshot, NodeError>;
    fn get_child_ids(&self, id: &str) -> Result<Vec<String>, NodeError>;
}

impl<B> DynUiBackend for B
where
    B: UiBackend + Send + Sync,
    B::Node: Send,
{
    fn get_node_snapshot(&self, id: &str) -> Result<NodeSnapshot, NodeError> {
        self.get_node(id).map(|n| NodeSnapshot::from_node(&n))
    }

    fn get_root_snapshot(&self) -> Result<NodeSnapshot, NodeError> {
        self.get_root().map(|n| NodeSnapshot::from_node(&n))
    }

    fn get_child_ids(&self, id: &str) -> Result<Vec<String>, NodeError> {
        UiBackend::get_child_ids(self, id)
    }
}

pub struct BoxedBackend {
    inner: Box<dyn DynUiBackend>,
    name: String,
}

impl BoxedBackend {
    pub fn new<B>(backend: B, name: impl Into<String>) -> Self
    where
        B: UiBackend + Send + Sync + 'static,
        B::Node: Send + 'static,
    {
        Self {
            inner: Box::new(backend),
            name: name.into(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

impl fmt::Debug for BoxedBackend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BoxedBackend")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl UiBackend for BoxedBackend {
    type Node = NodeSnapshot;

    fn get_node(&self, id: &str) -> Result<Self::Node, NodeError> {
        self.inner.get_node_snapshot(id)
    }

    fn get_root(&self) -> Result<Self::Node, NodeError> {
        self.inner.get_root_snapshot()
    }

    fn get_child_ids(&self, id: &str) -> Result<Vec<String>, NodeError> {
        self.inner.get_child_ids(id)
    }
}
