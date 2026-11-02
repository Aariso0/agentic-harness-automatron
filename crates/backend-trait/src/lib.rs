use std::fmt;
use thiserror::Error;
use ui_introspection_error::IntrospectionError;

/// Errors that can occur when querying an OS accessibility API.
///
/// These are the errors a *backend* raises. They convert into the shared
/// [`IntrospectionError`] vocabulary at the core boundary, so the core speaks
/// one error type regardless of which platform produced the failure (D7).
#[derive(Debug, Error)]
pub enum NodeError {
    #[error("The requested node is stale or no longer exists")]
    StaleNode,
    #[error("Underlying platform error: {0}")]
    Platform(String),
}

/// A standard interface for reading node properties across any OS.
///
/// Only `id`, `role`, and `name` are required. The richer accessors default to
/// `None`, which the schema treats as "not reported by the OS" (R2.4) — never
/// as `false`. A backend that can report bounds or state overrides them; a
/// backend that cannot is still a valid backend, and the finalizer records the
/// unknown state instead of inventing values.
pub trait UiNode {
    fn id(&self) -> String;
    fn role(&self) -> String;
    fn name(&self) -> Option<String>;

    /// Bounding rectangle `[x, y, width, height]` in screen space.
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
    /// Whether the element is visible in the current screen state.
    ///
    /// `None` means the OS did not report it; the finalizer conservatively
    /// treats unknown visibility as visible.
    fn visible(&self) -> Option<bool> {
        None
    }
}

/// A detached, owned copy of a node's full observable state.
///
/// This is the bridge that lets the daemon hold a heterogeneous backend behind
/// a single object-safe trait without exposing the backend's associated type.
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
    /// Copies every accessor from any [`UiNode`].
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
            // A vanished node maps to the stale element variant (R5.2).
            NodeError::StaleNode => IntrospectionError::ElementStale(err.to_string()),
            // A platform-level failure is a backend that could not be reached.
            // `Platform` is also used for genuine internal faults; the message
            // is preserved either way so nothing is lost.
            NodeError::Platform(_) => IntrospectionError::BackendUnavailable(err.to_string()),
        }
    }
}

/// The core contract that every OS backend must implement.
pub trait UiBackend {
    // We restrict the associated type to only allow types that implement UiNode
    type Node: UiNode;

    fn get_node(&self, id: &str) -> Result<Self::Node, NodeError>;
    fn get_root(&self) -> Result<Self::Node, NodeError>;
    fn get_child_ids(&self, id: &str) -> Result<Vec<String>, NodeError>;
}

/// Object-safe mirror of [`UiBackend`] used by the daemon.
///
/// A trait with an associated type cannot be used as `dyn UiBackend`. Snapshot
/// copies the observable state at the boundary, so the daemon can hold one
/// backend type without the finalizer knowing which platform produced it.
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

/// A [`UiBackend`] that erases the concrete backend type.
pub struct BoxedBackend {
    inner: Box<dyn DynUiBackend>,
    name: String,
}

impl BoxedBackend {
    /// Wraps any concrete backend.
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

    /// The human-readable backend name used by `doctor`.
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
