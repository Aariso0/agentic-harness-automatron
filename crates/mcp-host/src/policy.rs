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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Risk {
    Read,
    Mutation,
    Shell,
    Credential,
    ThirdParty,
}

#[derive(Debug)]
pub struct ToolCall<'a> {
    pub server: &'a str,
    pub tool: &'a str,
    pub arguments: Option<&'a Map<String, Value>>,
}

impl ToolCall<'_> {
    pub fn aggregate_name(&self) -> String {
        format!("{}.{}", self.server, self.tool)
    }
}

#[derive(Debug)]
pub enum Decision {
    Allow,
    Deny(WireError),
}

pub trait PolicyHook: Send + Sync {
    fn authorize(&self, call: &ToolCall<'_>) -> Decision;
}

#[derive(Debug, Clone, Default)]
pub struct AllowListPolicy {
    allowed: Vec<String>,
}

impl AllowListPolicy {
    pub fn new<I, S>(allowed: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            allowed: allowed.into_iter().map(Into::into).collect(),
        }
    }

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
