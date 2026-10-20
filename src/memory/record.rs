use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A single durable memory record stored in the append-only JSON Lines store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MemoryRecord {
    pub key: String,
    pub content: String,
    pub tags: Vec<String>,
    pub pinned: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub revision: u64,
}

/// Metadata only for a memory record (never includes record bodies).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MemoryMetadata {
    pub key: String,
    pub tags: Vec<String>,
    pub pinned: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub revision: u64,
}

impl From<&MemoryRecord> for MemoryMetadata {
    fn from(rec: &MemoryRecord) -> Self {
        Self {
            key: rec.key.clone(),
            tags: rec.tags.clone(),
            pinned: rec.pinned,
            created_at: rec.created_at,
            updated_at: rec.updated_at,
            revision: rec.revision,
        }
    }
}

/// A recalled memory fragment, explicitly carrying the untrusted-data marker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MemoryFragment {
    pub key: String,
    pub content: String,
    pub tags: Vec<String>,
    pub pinned: bool,
    pub updated_at: DateTime<Utc>,
    pub revision: u64,
    pub trust: String, // always "untrusted_data"
}

impl From<&MemoryRecord> for MemoryFragment {
    fn from(rec: &MemoryRecord) -> Self {
        Self {
            key: rec.key.clone(),
            content: rec.content.clone(),
            tags: rec.tags.clone(),
            pinned: rec.pinned,
            updated_at: rec.updated_at,
            revision: rec.revision,
            trust: "untrusted_data".to_string(),
        }
    }
}

/// Pre-rendered, token-budgeted digest for session priming.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MemoryBriefing {
    pub content: String,
    pub record_count: usize,
    pub estimated_tokens: usize,
    pub trust: String, // always "untrusted_data"
}
