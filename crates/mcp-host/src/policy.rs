//! The permission hook in front of every dispatch.
//!
//! The host never decides access itself. It calls a [`PolicyHook`] and obeys
//! the answer. The daemon plugs `fs-permission-gate` in here; a hook that says
//! nothing is not possible, because constructing the host requires one.
//!
//! The hook is synchronous on purpose: it runs before the call task is spawned
//! and must not perform I/O. A gate that needs the UI to answer returns
//! `ConsentRequired` and the gateway waits for the decision elsewhere.

use harness_ipc::WireError;
use serde_json::{Map, Value};

/// The risk class of a tool, per `docs/protocol.md` §15.
///
/// The gateway does not derive it from the tool name; the hook decides, because
/// only the policy knows whether "read" means a tree read or a file read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Risk {
    /// Reversible inspection with no screen or disk mutation.
    Read,
    /// A click, a write, a delete, a clipboard write.
    Mutation,
    /// Arbitrary command execution; always prompts, never persistent.
    Shell,
    /// Tier-2 credential material.
    Credential,
    /// Anything from a sandboxed third-party server, even a declared read.
    ThirdParty,
}

/// One call, as the hook sees it.
#[derive(Debug)]
pub struct ToolCall<'a> {
    /// Namespaced server id, e.g. `ui`.
    pub server: &'a str,
    /// Bare tool name on that server, e.g. `get_ui_tree`.
    pub tool: &'a str,
    /// Arguments exactly as the caller sent them.
    pub arguments: Option<&'a Map<String, Value>>,
}

impl ToolCall<'_> {
    /// The aggregated name, `server.tool`.
    pub fn aggregate_name(&self) -> String {
        format!("{}.{}", self.server, self.tool)
    }
}

/// What the hook decided.
#[derive(Debug)]
pub enum Decision {
    /// Dispatch the call.
    Allow,
    /// Refuse it. The error is returned to the caller as a typed tool result.
    Deny(WireError),
}

/// A permission decision for one dispatch. Implemented by the daemon over
/// `fs-permission-gate`.
pub trait PolicyHook: Send + Sync {
    /// Decide before the call is dispatched. Never panics; a hook that cannot
    /// decide denies.
    fn authorize(&self, call: &ToolCall<'_>) -> Decision;
}

/// A fail-closed allowlist: only the named `server.tool` entries are callable.
///
/// The daemon starts with the read-only first-party tools and grows the list as
/// each module lands. Anything absent is denied, which is the safe direction for
/// a process that will eventually hold shell and filesystem tools.
#[derive(Debug, Clone, Default)]
pub struct AllowListPolicy {
    allowed: Vec<String>,
}

impl AllowListPolicy {
    /// Builds the policy from aggregated tool names.
    pub fn new<I, S>(allowed: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            allowed: allowed.into_iter().map(Into::into).collect(),
        }
    }

    /// The names this policy allows.
    pub fn allowed(&self) -> &[String] {
        &self.allowed
    }
}

impl PolicyHook for AllowListPolicy {
    fn authorize(&self, call: &ToolCall<'_>) -> Decision {
        let name = call.aggregate_name();
        if self.allowed.iter().any(|allowed| allowed == &name) {
            Decision::Allow
        } else {
            Decision::Deny(WireError::coded(
                "ConsentDenied",
                format!("no consent decision allows the tool `{name}`"),
                false,
            ))
        }
    }
}
