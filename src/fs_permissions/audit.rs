use super::allowlist::PathOperation;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Outcome classification for an access decision event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionOutcome {
    GrantedAllowed,
    GrantedUserConsent,
    /// Tier 2 Credential Gate granted access to a `denied_paths` match.
    ///
    /// Tracked separately for non-repudiation: this outcome means an operator
    /// credential overrode an explicit deny-override rule for the session.
    GrantedCredentialOverride,
    DeniedByPolicy,
    DeniedByUser,
    DeniedHighRiskAuthFailed,
    DeniedCapabilityDisabled,
}

impl std::fmt::Display for DecisionOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecisionOutcome::GrantedAllowed => write!(f, "granted_allowed"),
            DecisionOutcome::GrantedUserConsent => write!(f, "granted_user_consent"),
            DecisionOutcome::GrantedCredentialOverride => write!(f, "granted_credential_override"),
            DecisionOutcome::DeniedByPolicy => write!(f, "denied_by_policy"),
            DecisionOutcome::DeniedByUser => write!(f, "denied_by_user"),
            DecisionOutcome::DeniedHighRiskAuthFailed => write!(f, "denied_high_risk_auth_failed"),
            DecisionOutcome::DeniedCapabilityDisabled => write!(f, "denied_capability_disabled"),
        }
    }
}

/// Durable audit record serialized as JSONL into `audit/audit.log`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditRecord {
    pub id: String,
    pub timestamp: DateTime<Utc>,
    pub agent_id: Option<String>,
    pub path: String,
    pub operation: PathOperation,
    pub outcome: DecisionOutcome,
    pub reason: Option<String>,
    pub duration_ms: Option<u64>,
}

/// Synchronous durable audit logger.
///
/// CRITICAL INVARIANT (from Build Notes):
/// Must write logs synchronously to disk using `std::fs` and `sync_data()`,
/// ensuring crash-induced logs are never lost in an un-flushed buffer.
pub struct AuditLoggerSync {
    log_path: PathBuf,
    file: Mutex<File>,
}

impl AuditLoggerSync {
    /// Initialize the synchronous logger at the given path.
    /// Creates parent directories if missing.
    pub fn new(log_path: impl Into<PathBuf>) -> Result<Self, std::io::Error> {
        let path = log_path.into();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;

        Ok(Self {
            log_path: path,
            file: Mutex::new(file),
        })
    }

    /// Default constructor pointing to `./audit/audit.log`.
    pub fn default_path() -> Result<Self, std::io::Error> {
        Self::new("audit/audit.log")
    }

    /// Write an audit record synchronously and flush to physical disk.
    pub fn log_event(&self, record: &AuditRecord) -> Result<(), std::io::Error> {
        let mut line = serde_json::to_string(record)?;
        line.push('\n');

        let mut file = self.file.lock().unwrap();
        file.write_all(line.as_bytes())?;
        // Synchronously commit to durable storage (fdatasync/fsync)
        file.sync_data()?;
        Ok(())
    }

    /// Convenience logger for permission gate decisions.
    pub fn record_decision(
        &self,
        agent_id: Option<&str>,
        path: &Path,
        operation: PathOperation,
        outcome: DecisionOutcome,
        reason: Option<&str>,
        duration_ms: Option<u64>,
    ) -> Result<AuditRecord, std::io::Error> {
        let record = AuditRecord {
            id: generate_event_id(),
            timestamp: Utc::now(),
            agent_id: agent_id.map(|s| s.to_string()),
            path: path.to_string_lossy().to_string(),
            operation,
            outcome,
            reason: reason.map(|s| s.to_string()),
            duration_ms,
        };

        self.log_event(&record)?;
        Ok(record)
    }

    /// Read the most recent N records from the log file.
    pub fn read_recent(&self, limit: usize) -> Result<Vec<AuditRecord>, std::io::Error> {
        if !self.log_path.exists() {
            return Ok(Vec::new());
        }

        let file = File::open(&self.log_path)?;
        let reader = BufReader::new(file);

        let mut records = Vec::new();
        for line in reader.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(rec) = serde_json::from_str::<AuditRecord>(&line) {
                records.push(rec);
            }
        }

        if records.len() > limit {
            Ok(records[records.len() - limit..].to_vec())
        } else {
            Ok(records)
        }
    }

    /// Calculate summary counts of all logged outcomes.
    pub fn statistics(&self) -> Result<HashMap<String, usize>, std::io::Error> {
        let mut stats = HashMap::new();
        if !self.log_path.exists() {
            return Ok(stats);
        }

        let file = File::open(&self.log_path)?;
        let reader = BufReader::new(file);

        for line in reader.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(rec) = serde_json::from_str::<AuditRecord>(&line) {
                *stats.entry(rec.outcome.to_string()).or_insert(0) += 1;
            }
        }

        Ok(stats)
    }

    pub fn log_path(&self) -> &Path {
        &self.log_path
    }
}

/// Helper to generate a unique random event id.
fn generate_event_id() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("audit-{:x}-{:x}", now.as_secs(), now.subsec_nanos())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sync_audit_durability() {
        let dir = std::env::temp_dir().join(format!("test_audit_{}", generate_event_id()));
        let log_file = dir.join("audit.log");

        let logger = AuditLoggerSync::new(&log_file).expect("Failed to create logger");

        let rec = logger
            .record_decision(
                Some("agent-test"),
                Path::new("/project/src/main.rs"),
                PathOperation::Read,
                DecisionOutcome::GrantedAllowed,
                None,
                Some(12),
            )
            .expect("Failed to log record");

        assert_eq!(rec.outcome, DecisionOutcome::GrantedAllowed);

        // Verify it was written synchronously
        let recent = logger.read_recent(10).expect("Failed to read");
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].path, "/project/src/main.rs");

        // Clean up
        let _ = fs::remove_file(&log_file);
        let _ = fs::remove_dir(&dir);
    }
}
