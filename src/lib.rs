//! Agentic Desktop Automation Harness: FS Permission Gate Module
//!
//! Provides glob-based filesystem allowlists, two-tier policy enforcement
//! (General Consent Gate and Credential Gate), deny-override precedence logic,
//! asynchronous operator consent bridges, and synchronous durable audit logging.

pub mod fs_permissions;
pub mod ipc;
pub mod lifecycle;
pub mod memory;

pub use fs_permissions::{
    AllowCheckResult, AllowList, AllowListConfig, AuditLoggerSync, AuditRecord,
    AutomatedConsentHandler, ChannelConsentBridge, ConsentError, ConsentHandler, ConsentRequest,
    ConsentResponse, CredentialGrant, DecisionOutcome, FsPermissionGate, PasswordVault,
    PathOperation, PermissionDecision, ScopeExpansion, SecretManager, is_credential_material,
};

pub use memory::{
    record::{MemoryBriefing, MemoryFragment, MemoryMetadata, MemoryRecord},
    MemoryStore,
};
