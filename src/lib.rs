//! Agentic Desktop Automation Harness: Permission Gate Module
//!
//! Provides glob-based filesystem allowlists, deny-override enforcement,
//! asynchronous operator consent bridges, and synchronous durable audit logging.

pub mod permissions;

pub use permissions::{
    AllowCheckResult, AllowList, AllowListConfig, AuditLoggerSync, AuditRecord,
    AutomatedConsentHandler, ChannelConsentBridge, ConsentError, ConsentHandler, ConsentRequest,
    ConsentResponse, DecisionOutcome, PathOperation, PermissionDecision, PermissionGate,
    ScopeExpansion,
};
