use atspi::proxy::accessible::{AccessibleProxy, ObjectRefExt};
use atspi::{AccessibilityConnection, ObjectRefOwned};
use serde::Serialize;
use std::collections::HashSet;

/// Owned representation of one AT-SPI accessible object.
#[derive(Debug, Serialize)]
pub struct UiNode {
    /// D-Bus service name of the object, when available.
    pub bus_name: String,

    /// D-Bus object path.
    pub object_path: String,

    /// Accessible role, e.g. "push button", "frame", "entry".
    pub role: Option<String>,

    /// Accessible name.
    pub name: Option<String>,

    /// Accessible description.
    pub description: Option<String>,

    /// Current AT-SPI states.
    pub states: Vec<String>,

    /// Number of children reported by the Accessible interface.
    pub child_count: Option<i32>,

    /// Recursively discovered accessible children.
    pub children: Vec<UiNode>,
}

/// A top-level application plus its accessible object tree.
#[derive(Debug, Serialize)]
pub struct ApplicationTree {
    pub bus_name: String,
    pub object_path: String,
    pub tree: UiNode,
}

pub async fn build_tree(root: AccessibleProxy<'_>) -> UiNode {
    let connection = root.inner().connection().clone();

    struct Frame {
        node: UiNode,
        remaining_children: Vec<ObjectRefOwned>,
    }

    async fn metadata(proxy: &AccessibleProxy<'_>) -> UiNode {
        let bus_name = proxy.inner().destination().to_string();
        let object_path = proxy.inner().path().to_string();

        let role = proxy.get_role().await.ok().map(|role| role.to_string());

        let name = proxy.name().await.ok().filter(|name| !name.is_empty());

        let description = proxy
            .description()
            .await
            .ok()
            .filter(|description| !description.is_empty());

        let states = proxy
            .get_state()
            .await
            .map(|state_set| {
                state_set
                    .into_iter()
                    .map(|state| state.to_string())
                    .collect()
            })
            .unwrap_or_default();

        let child_count = proxy.child_count().await.ok();

        UiNode {
            bus_name,
            object_path,
            role,
            name,
            description,
            states,
            child_count,
            children: Vec::new(),
        }
    }

    async fn open_child(
        object_ref: ObjectRefOwned,
        connection: &atspi::zbus::Connection,
    ) -> Option<(AccessibleProxy<'_>, Vec<ObjectRefOwned>)> {
        if object_ref.is_null() {
            return None;
        }

        let proxy = object_ref.into_accessible_proxy(connection).await.ok()?;
        let children = proxy.get_children().await.unwrap_or_default();

        Some((proxy, children))
    }

    let mut first_children = root.get_children().await.unwrap_or_default();

    // Keep the root itself in the result.
    let root_node = metadata(&root).await;

    let mut stack = vec![Frame {
        node: root_node,
        remaining_children: std::mem::take(&mut first_children),
    }];
    // Some applications expose the same accessible object through more than
    // one child reference. Keep the dump finite and avoid repeating subtrees.
    let mut visited = HashSet::new();
    visited.insert((
        stack[0].node.bus_name.clone(),
        stack[0].node.object_path.clone(),
    ));

    while let Some(frame) = stack.last_mut() {
        let Some(next_ref) = frame.remaining_children.pop() else {
            let finished = stack.pop().expect("stack is non-empty");

            if let Some(parent) = stack.last_mut() {
                parent.node.children.push(finished.node);
                continue;
            }

            return finished.node;
        };

        let Some((proxy, children)) = open_child(next_ref, &connection).await else {
            continue;
        };

        let node = metadata(&proxy).await;
        if !visited.insert((node.bus_name.clone(), node.object_path.clone())) {
            continue;
        }

        stack.push(Frame {
            node,
            remaining_children: children.into_iter().rev().collect(),
        });
    }

    unreachable!("root frame must eventually be completed")
}

/// Enumerate every top-level application registered on the AT-SPI bus.
pub async fn dump_applications(connection: &AccessibilityConnection) -> Vec<ApplicationTree> {
    let registry = match connection.root_accessible_on_registry().await {
        Ok(registry) => registry,
        Err(err) => {
            eprintln!("Unable to obtain AT-SPI registry root: {err}");
            return Vec::new();
        }
    };

    let objects = match registry.get_children().await {
        Ok(objects) => objects,
        Err(err) => {
            eprintln!("Unable to enumerate applications: {err}");
            return Vec::new();
        }
    };

    let dbus = connection.connection();
    let mut applications = Vec::new();

    for object in objects {
        if object.is_null() {
            continue;
        }

        let bus_name = object
            .name()
            .map(|name| name.to_string())
            .unwrap_or_else(|| "<unknown>".to_string());

        let object_path = object.path().to_string();

        let proxy = match object.into_accessible_proxy(dbus).await {
            Ok(proxy) => proxy,
            Err(err) => {
                eprintln!("Skipping inaccessible application {bus_name}: {err}");
                continue;
            }
        };

        let tree = build_tree(proxy).await;

        applications.push(ApplicationTree {
            bus_name,
            object_path,
            tree,
        });
    }

    applications
}

pub async fn dump_applications_matching(
    connection: &AccessibilityConnection,
    requested: Option<&str>,
) -> Vec<ApplicationTree> {
    let all = dump_applications(connection).await;

    let Some(requested) = requested else {
        return all;
    };

    let requested = requested.to_lowercase();

    all.into_iter()
        .filter(|app| {
            app.tree
                .name
                .as_deref()
                .unwrap_or("")
                .to_lowercase()
                .contains(&requested)
        })
        .collect()
}
