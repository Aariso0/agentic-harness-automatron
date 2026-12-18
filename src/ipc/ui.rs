//! The daemon-side UI-introspection service.
//!
//! The wire payloads (`UiRequest`, `UiResponse`, `WireError`) live in the
//! `harness-ipc` leaf crate so the daemon and the MCP server share one
//! definition. This module owns the *service*: the one introspector, its
//! cache, and its revision counter.
//!
//! The MCP server never opens an accessibility backend. It sends a request over
//! the harness IPC socket and receives a response or a typed error. That keeps
//! the cache, the revision counter, and the audit trail in one process.

use std::sync::Arc;

use crate::lifecycle::SessionLifecycle;
use backend_trait::{BoxedBackend, UiBackend};
use ui_introspection::{ExtractOptions, Introspector, NodeId, TreeBudget};

pub use harness_ipc::{default_limit, UiRequest, UiResponse, WireError};

/// The daemon's UI-introspection service.
///
/// Holds the one [`Introspector`] (and therefore the one cache and revision
/// counter) for the process. Cheap to clone behind an `Arc`.
pub struct UiService {
    inner: Option<Arc<Introspector<BoxedBackend>>>,
}

impl UiService {
    /// Wraps a concrete backend behind the object-safe boundary.
    pub fn with_backend<B>(backend: B, name: impl Into<String>) -> Self
    where
        B: UiBackend + Send + Sync + 'static,
        B::Node: Send + 'static,
    {
        let name = name.into();
        let boxed = BoxedBackend::new(backend, name.clone());
        Self {
            inner: Some(Arc::new(Introspector::new(boxed, name))),
        }
    }

    /// A service with no backend: every call fails with `BackendUnavailable`.
    pub fn disabled() -> Self {
        Self { inner: None }
    }

    /// Whether a backend is configured.
    pub fn is_enabled(&self) -> bool {
        self.inner.is_some()
    }

    /// Handles one request. Every failure is a typed [`WireError`]; an empty
    /// successful result stays distinguishable from a failure.
    pub fn handle(&self, request: UiRequest) -> Result<UiResponse, WireError> {
        let Some(introspector) = &self.inner else {
            return Err(WireError::no_backend());
        };

        match request {
            UiRequest::GetUiTree {
                root_id,
                include_collapsed,
            } => {
                let root_id = match root_id {
                    Some(raw) => Some(raw.parse::<NodeId>().map_err(|err| {
                        WireError::invalid_argument(format!(
                            "root_id {raw:?} is not a valid node id: {err}"
                        ))
                    })?),
                    None => None,
                };

                let tree = introspector
                    .get_ui_tree(&ExtractOptions {
                        root_id,
                        include_collapsed,
                        budget: TreeBudget::default(),
                    })
                    .map_err(WireError::from)?;

                Ok(UiResponse::GetUiTree {
                    tree: Arc::unwrap_or_clone(tree),
                })
            }

            UiRequest::FindElement {
                query,
                limit,
                root_id,
            } => {
                let root_id = match root_id {
                    Some(raw) => Some(raw.parse::<NodeId>().map_err(|err| {
                        WireError::invalid_argument(format!(
                            "root_id {raw:?} is not a valid node id: {err}"
                        ))
                    })?),
                    None => None,
                };

                let result = introspector
                    .find_element_scoped(&query, limit, false, TreeBudget::default(), root_id)
                    .map_err(WireError::from)?;
                Ok(UiResponse::FindElement { result })
            }

            UiRequest::Invalidate => Ok(UiResponse::Invalidate {
                revision: introspector.invalidate(),
            }),

            UiRequest::Doctor => Ok(UiResponse::Doctor {
                report: introspector.doctor(),
            }),

            UiRequest::GetSessionStatus => Err(WireError::internal(
                "session status must be handled by the daemon IPC server",
            )),

            UiRequest::Ping => Ok(UiResponse::Pong),
        }
    }

    /// Handles daemon requests that need both introspection and lifecycle state.
    pub fn handle_with_lifecycle(
        &self,
        request: UiRequest,
        lifecycle: &SessionLifecycle,
    ) -> Result<UiResponse, WireError> {
        if let UiRequest::GetSessionStatus = &request {
            let status = lifecycle.get_session_status();
            return Ok(UiResponse::GetSessionStatus {
                running: status.running,
                ui_attached: status.ui_attached,
                scope: status.scope,
            });
        }
        self.handle(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use backend_fixture::demo_tree;

    fn service() -> UiService {
        UiService::with_backend(demo_tree(), "fixture")
    }

    #[test]
    fn get_ui_tree_round_trips_through_the_wire_shape() {
        let response = service()
            .handle(UiRequest::GetUiTree {
                root_id: None,
                include_collapsed: false,
            })
            .expect("fixture request");

        let UiResponse::GetUiTree { tree } = response else {
            unreachable!("wrong response variant");
        };
        assert!(!tree.nodes.is_empty());

        let json = serde_json::to_string(&UiResponse::GetUiTree { tree }).expect("serialize");
        let back: UiResponse = serde_json::from_str(&json).expect("deserialize");
        assert!(matches!(back, UiResponse::GetUiTree { .. }));
    }

    #[test]
    fn invalid_root_id_is_a_typed_error() {
        let err = service()
            .handle(UiRequest::GetUiTree {
                root_id: Some("not a path".to_string()),
                include_collapsed: false,
            })
            .expect_err("bad root id");

        assert_eq!(err.code, "InvalidArgument");
        assert!(!err.retryable);
    }

    #[test]
    fn malformed_query_is_not_an_empty_result() {
        let err = service()
            .handle(UiRequest::FindElement {
                query: "button[name=".to_string(),
                limit: 50,
                root_id: None,
            })
            .expect_err("bad query");

        assert_eq!(err.code, "InvalidQuery");
        assert!(!err.retryable);
    }

    #[test]
    fn no_matches_is_a_success() {
        let response = service()
            .handle(UiRequest::FindElement {
                query: "button[name='Nope']".to_string(),
                limit: 50,
                root_id: None,
            })
            .expect("valid query");
        let UiResponse::FindElement { result } = response else {
            unreachable!("wrong response variant");
        };
        assert!(result.matched.is_empty());
        assert!(result.nodes.is_empty());
    }

    #[test]
    fn disabled_service_fails_with_a_named_backend_error() {
        let err = UiService::disabled()
            .handle(UiRequest::Doctor)
            .expect_err("no backend");
        assert_eq!(err.code, "BackendUnavailable");
        assert!(err.retryable);
        assert!(err.detail.as_deref().unwrap_or("").contains("--ui-backend"));
    }

    #[test]
    fn state_is_shared_across_calls() {
        let service = service();
        let revision = match service.handle(UiRequest::Invalidate).expect("invalidate") {
            UiResponse::Invalidate { revision } => revision,
            _ => unreachable!("wrong response variant"),
        };
        let tree = match service
            .handle(UiRequest::GetUiTree {
                root_id: None,
                include_collapsed: false,
            })
            .expect("tree")
        {
            UiResponse::GetUiTree { tree } => tree,
            _ => unreachable!("wrong response variant"),
        };
        assert!(tree.revision > revision);
    }
}
