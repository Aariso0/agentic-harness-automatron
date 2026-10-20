pub mod budget;
pub mod record;
pub mod screen;
pub mod select;

use crate::fs_permissions::{
    FsPermissionGate, PathOperation, PermissionDecision,
};
use budget::{estimate_tokens, UNTRUSTED_DELIMITER_END, UNTRUSTED_DELIMITER_START};
use record::{MemoryBriefing, MemoryFragment, MemoryMetadata, MemoryRecord};
use screen::contains_credential_material;
use select::{select_records, RecallQuery};
use std::sync::Arc;
use tokio::fs::{File, OpenOptions};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

pub struct MemoryStore {
    store_path: std::path::PathBuf,
    gate: Arc<FsPermissionGate>,
}

impl MemoryStore {
    pub fn new(store_path: impl Into<std::path::PathBuf>, gate: Arc<FsPermissionGate>) -> Self {
        Self {
            store_path: store_path.into(),
            gate,
        }
    }

    /// Helper to enforce permission gate on memory storage path
    async fn check_permission(&self, op: PathOperation) -> Result<(), std::io::Error> {
        let decision = self.gate.check_permission(Some("agent-memory"), &self.store_path, op).await;
        match decision {
            PermissionDecision::Granted => Ok(()),
            PermissionDecision::Denied { reason } => {
                Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, reason))
            }
            PermissionDecision::PendingConsent { request_id } => {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    format!("Memory operation pending consent ({})", request_id),
                ))
            }
        }
    }

    /// Read all records from the JSONL store file
    async fn read_all_records(&self) -> Result<Vec<MemoryRecord>, std::io::Error> {
        self.check_permission(PathOperation::Read).await?;

        if !self.store_path.exists() {
            return Ok(Vec::new());
        }

        let file = File::open(&self.store_path).await?;
        let reader = BufReader::new(file);
        let mut lines = reader.lines();
        let mut records = Vec::new();

        while let Some(line) = lines.next_line().await? {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                if let Ok(rec) = serde_json::from_str::<MemoryRecord>(trimmed) {
                    records.push(rec);
                }
            }
        }

        Ok(records)
    }

    /// Create or update one durable memory record
    pub async fn remember(
        &self,
        key: &str,
        content: &str,
        tags: Vec<String>,
        pinned: bool,
    ) -> Result<(String, u64), std::io::Error> {
        // 1. Screen before write (invariant 3 & 7)
        if contains_credential_material(content) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "Refused to store memory record containing credential material (PEM or Bearer token)",
            ));
        }

        // 2. Permission check
        self.check_permission(PathOperation::Write).await?;

        // Ensure parent directory exists
        if let Some(parent) = self.store_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }

        let mut records = self.read_all_records().await?;
        let now = chrono::Utc::now();
        let mut revision = 1;

        // Check if key already exists to handle updates (revision bump)
        if let Some(existing) = records.iter_mut().find(|r| r.key == key) {
            existing.content = content.to_string();
            existing.tags = tags;
            existing.pinned = pinned;
            existing.updated_at = now;
            existing.revision += 1;
            revision = existing.revision;
        } else {
            let new_rec = MemoryRecord {
                key: key.to_string(),
                content: content.to_string(),
                tags,
                pinned,
                created_at: now,
                updated_at: now,
                revision: 1,
            };
            records.push(new_rec);
        }

        // Rewrite entire JSONL file
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&self.store_path)
            .await?;

        for rec in &records {
            let json = serde_json::to_string(rec)?;
            file.write_all(json.as_bytes()).await?;
            file.write_all(b"\n").await?;
        }
        file.flush().await?;

        Ok(("saved".to_string(), revision))
    }

    /// Read matching records ordered pinned-first then updated_at descending, truncated to budget
    pub async fn recall(&self, query: RecallQuery) -> Result<Vec<MemoryFragment>, std::io::Error> {
        let records = self.read_all_records().await?;
        let selected = select_records(&records, &query);

        let mut fragments = Vec::new();
        let mut current_tokens = 0;
        let token_budget = query.token_budget.unwrap_or(usize::MAX);

        for rec in selected {
            let fragment = MemoryFragment::from(&rec);
            let frag_tokens = estimate_tokens(&fragment.content);

            if current_tokens + frag_tokens > token_budget && !fragments.is_empty() {
                break;
            }

            current_tokens += frag_tokens;
            fragments.push(fragment);
        }

        Ok(fragments)
    }

    /// Pre-rendered, token-budgeted digest for session priming
    pub async fn get_briefing(&self, token_budget: Option<usize>) -> Result<MemoryBriefing, std::io::Error> {
        let records = self.read_all_records().await?;
        // Select all records, pinned first
        let selected = select_records(&records, &RecallQuery::default());

        let budget = token_budget.unwrap_or(2048);
        let mut digest_parts = Vec::new();
        let mut current_tokens = 0;
        let mut count = 0;

        for rec in selected {
            let entry = format!("- [{}] {}: {}\n", if rec.pinned { "PINNED" } else { "NOTE" }, rec.key, rec.content);
            let tokens = estimate_tokens(&entry);

            if current_tokens + tokens > budget && count > 0 {
                break;
            }

            digest_parts.push(entry);
            current_tokens += tokens;
            count += 1;
        }

        let raw_digest = digest_parts.join("");
        let content = format!(
            "{}\n{}\n{}",
            UNTRUSTED_DELIMITER_START, raw_digest, UNTRUSTED_DELIMITER_END
        );
        let estimated_tokens = estimate_tokens(&content);

        Ok(MemoryBriefing {
            content,
            record_count: count,
            estimated_tokens,
            trust: "untrusted_data".to_string(),
        })
    }

    /// Enumerate record metadata only (never bodies)
    pub async fn list_memories(&self) -> Result<Vec<MemoryMetadata>, std::io::Error> {
        let records = self.read_all_records().await?;
        Ok(records.iter().map(MemoryMetadata::from).collect())
    }

    /// Delete a memory record
    pub async fn forget(&self, key: &str) -> Result<String, std::io::Error> {
        self.check_permission(PathOperation::Delete).await?;

        let records = self.read_all_records().await?;
        let initial_len = records.len();
        let filtered: Vec<MemoryRecord> = records.into_iter().filter(|r| r.key != key).collect();

        if filtered.len() == initial_len {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, format!("Memory key not found: {}", key)));
        }

        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&self.store_path)
            .await?;

        for rec in &filtered {
            let json = serde_json::to_string(rec)?;
            file.write_all(json.as_bytes()).await?;
            file.write_all(b"\n").await?;
        }
        file.flush().await?;

        Ok("forgotten".to_string())
    }
}
