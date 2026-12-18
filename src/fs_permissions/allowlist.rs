use rullama_permission::{FilesystemCapabilities, PathPattern};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

const SECRET_SUFFIXES: &[&str] = &[
    "key", "pem", "p12", "pfx", "jks", "keystore", "ppk", "asc", "kdbx", "ovpn",
];

const SECRET_NAMES: &[&str] = &[
    ".netrc",
    "_netrc",
    ".npmrc",
    ".pypirc",
    ".pgpass",
    ".htpasswd",
    ".git-credentials",
    "id_dsa",
    "id_ecdsa",
    "id_ed25519",
];

const SECRET_KEY_BASENAMES: &[&str] = &["id_rsa"];

pub fn is_credential_material(target_path: &Path) -> bool {
    let Some(name) = target_path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();

    if lower == ".env" || lower.starts_with(".env.") {
        return true;
    }

    if SECRET_NAMES.contains(&lower.as_str()) {
        return true;
    }

    if SECRET_KEY_BASENAMES
        .iter()
        .any(|base| lower == *base || (lower.starts_with(base) && !lower.ends_with(".pub")))
    {
        return true;
    }

    match lower.rsplit_once('.') {
        Some((_stem, ext)) => SECRET_SUFFIXES.contains(&ext),
        None => false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathOperation {
    Read,
    Write,
    Delete,
    CreateDir,
    Execute,
}

impl fmt::Display for PathOperation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PathOperation::Read => write!(f, "read"),
            PathOperation::Write => write!(f, "write"),
            PathOperation::Delete => write!(f, "delete"),
            PathOperation::CreateDir => write!(f, "create_dir"),
            PathOperation::Execute => write!(f, "execute"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllowListConfig {
    #[serde(default)]
    pub read_paths: Vec<String>,
    #[serde(default)]
    pub write_paths: Vec<String>,
    #[serde(default)]
    pub denied_paths: Vec<String>,
    #[serde(default)]
    pub high_risk_paths: Vec<String>,
    #[serde(default)]
    pub follow_symlinks: bool,
    #[serde(default)]
    pub access_hidden: bool,
    #[serde(default)]
    pub max_write_size: Option<u64>,
    #[serde(default = "default_true")]
    pub can_delete: bool,
    #[serde(default = "default_true")]
    pub can_create_dirs: bool,
    #[serde(default = "default_true")]
    pub require_password_for_high_risk: bool,
    /// Disabled by default (Option A): shell execution requires explicit opt-in
    /// because admitted shell commands run with host OS permissions without an OS sandbox.
    #[serde(default)]
    pub can_execute_shell: bool,
    #[serde(default)]
    pub allowed_shell_commands: Vec<String>,
}

fn default_true() -> bool {
    true
}

impl Default for AllowListConfig {
    fn default() -> Self {
        Self {
            read_paths: vec!["./**".to_string()],
            write_paths: vec!["./output/**".to_string()],
            denied_paths: vec![
                "**/.git/**".to_string(),
                "**/.env*".to_string(),
                "/etc/**".to_string(),
                "/root/**".to_string(),
            ],
            high_risk_paths: vec![
                "/vault/**".to_string(),
                "**/vault/**".to_string(),
                "config/secrets/**".to_string(),
                "**/config/secrets/**".to_string(),
                "**/config/**".to_string(),
            ],
            follow_symlinks: false,
            access_hidden: false,
            max_write_size: Some(10 * 1024 * 1024),
            can_delete: true,
            can_create_dirs: true,
            require_password_for_high_risk: true,
            can_execute_shell: false,
            allowed_shell_commands: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialGrant {
    ExactFile,
    DirectoryTree,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AllowCheckResult {
    Allowed,
    Denied {
        reason: String,
    },
    HighRisk {
        matched_pattern: String,
        overrode_deny: bool,
    },
    OutOfScope,
}

impl AllowCheckResult {
    pub fn needs_credential(&self) -> bool {
        matches!(self, AllowCheckResult::HighRisk { .. })
    }
}

#[derive(Debug, Clone)]
pub struct AllowList {
    pub capabilities: FilesystemCapabilities,
    pub high_risk_patterns: Vec<PathPattern>,
    config: AllowListConfig,
    persistent_config: AllowListConfig,
    credential_grants: HashMap<String, CredentialGrant>,
    session_shell_commands: Vec<String>,
}

impl AllowList {
    pub fn from_config(config: AllowListConfig) -> Self {
        let read_patterns: Vec<PathPattern> = config
            .read_paths
            .iter()
            .map(|p| PathPattern::new(p))
            .collect();

        let write_patterns: Vec<PathPattern> = config
            .write_paths
            .iter()
            .map(|p| PathPattern::new(p))
            .collect();

        let denied_patterns: Vec<PathPattern> = config
            .denied_paths
            .iter()
            .map(|p| PathPattern::new(p))
            .collect();

        let high_risk_patterns: Vec<PathPattern> = config
            .high_risk_paths
            .iter()
            .map(|p| PathPattern::new(p))
            .collect();

        let capabilities = FilesystemCapabilities {
            read_paths: read_patterns,
            write_paths: write_patterns,
            denied_paths: denied_patterns,
            follow_symlinks: config.follow_symlinks,
            access_hidden: config.access_hidden,
            max_write_size: config.max_write_size,
            can_delete: config.can_delete,
            can_create_dirs: config.can_create_dirs,
        };

        let persistent_config = config.clone();

        Self {
            capabilities,
            high_risk_patterns,
            config,
            persistent_config,
            credential_grants: HashMap::new(),
            session_shell_commands: Vec::new(),
        }
    }

    pub fn load_from_file(
        path: impl AsRef<Path>,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let content = fs::read_to_string(path)?;
        let config: AllowListConfig = serde_json::from_str(&content)?;
        Ok(Self::from_config(config))
    }

    pub fn save_to_file(
        &self,
        path: impl AsRef<Path>,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        Self::save_config_atomic(path, &self.persistent_config)
    }

    /// Atomically writes `config` to `path` via a synced temporary file and rename,
    /// ensuring partial writes cannot corrupt the policy file and session grants stay excluded.
    pub fn save_config_atomic(
        path: impl AsRef<Path>,
        config: &AllowListConfig,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let target = path.as_ref();
        let parent = match target.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        };
        fs::create_dir_all(parent)?;

        let json = serde_json::to_string_pretty(config)?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp_path = parent.join(format!(
            ".permissions.tmp.{}.{}.{}",
            std::process::id(),
            nanos,
            seq
        ));

        let write_result = (|| -> std::io::Result<()> {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp_path)?;
            file.write_all(json.as_bytes())?;
            file.sync_all()?;
            drop(file);
            fs::rename(&tmp_path, target)?;
            Ok(())
        })();

        if let Err(err) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(Box::new(err));
        }

        Ok(())
    }

    pub fn check_path(&self, target_path: &Path, op: PathOperation) -> AllowCheckResult {
        match op {
            PathOperation::Delete if !self.capabilities.can_delete => {
                return AllowCheckResult::Denied {
                    reason:
                        "Deletion operations are globally forbidden by capability configuration"
                            .into(),
                };
            }
            PathOperation::CreateDir if !self.capabilities.can_create_dirs => {
                return AllowCheckResult::Denied {
                    reason: "Directory creation is globally forbidden by capability configuration"
                        .into(),
                };
            }
            PathOperation::Execute => {
                return AllowCheckResult::Denied {
                    reason: "Shell commands must be checked via check_shell".into(),
                };
            }
            _ => {}
        }

        let normalized_paths = self.normalize_candidates(target_path);

        if self.matches_credential_grant(&normalized_paths) {
            return AllowCheckResult::Allowed;
        }

        if let Some(restricted) = self.scan_restricted(&normalized_paths) {
            return restricted;
        }

        for path_str in &normalized_paths {
            let patterns = match op {
                PathOperation::Read => &self.capabilities.read_paths,
                PathOperation::Write | PathOperation::Delete | PathOperation::CreateDir => {
                    &self.capabilities.write_paths
                }
                PathOperation::Execute => unreachable!(),
            };

            if patterns.iter().any(|p| p.matches(path_str)) {
                return AllowCheckResult::Allowed;
            }
        }

        AllowCheckResult::OutOfScope
    }

    pub fn check_shell(&self, command: &str) -> AllowCheckResult {
        if !self.config.can_execute_shell {
            return AllowCheckResult::Denied {
                reason: "Shell execution is globally forbidden by capability configuration".into(),
            };
        }

        if command.trim().is_empty() {
            return AllowCheckResult::Denied {
                reason: "Empty shell command is not allowed".into(),
            };
        }

        // Exact untrimmed command comparison prevents whitespace normalization conflation.
        let allowed = self
            .config
            .allowed_shell_commands
            .iter()
            .any(|entry| entry == command)
            || self
                .session_shell_commands
                .iter()
                .any(|entry| entry == command);

        if allowed {
            AllowCheckResult::Allowed
        } else {
            AllowCheckResult::OutOfScope
        }
    }

    /// Expands shell allowlist for the current session only (never persisted to `persistent_config`).
    pub fn expand_allowed_shell(&mut self, command: &str) {
        if command.trim().is_empty() {
            return;
        }
        if !self
            .session_shell_commands
            .iter()
            .any(|existing| existing == command)
        {
            self.session_shell_commands.push(command.to_string());
        }
    }

    /// Builds a candidate persistent config adding `command` without mutating `self`
    /// and without copying any session-only grants.
    pub fn stage_persistent_shell(&self, command: &str) -> AllowListConfig {
        let mut cfg = self.persistent_config.clone();
        if !command.trim().is_empty()
            && !cfg
                .allowed_shell_commands
                .iter()
                .any(|existing| existing == command)
        {
            cfg.allowed_shell_commands.push(command.to_string());
        }
        cfg
    }

    /// Commits a persistent shell command grant in memory after durable persistence succeeds.
    pub fn commit_persistent_shell(&mut self, command: &str) {
        if command.trim().is_empty() {
            return;
        }
        if !self
            .persistent_config
            .allowed_shell_commands
            .iter()
            .any(|existing| existing == command)
        {
            self.persistent_config
                .allowed_shell_commands
                .push(command.to_string());
        }
        if !self
            .config
            .allowed_shell_commands
            .iter()
            .any(|existing| existing == command)
        {
            self.config.allowed_shell_commands.push(command.to_string());
        }
    }

    fn scan_restricted(&self, candidates: &[String]) -> Option<AllowCheckResult> {
        for path_str in candidates {
            for pattern in &self.capabilities.denied_paths {
                if pattern.matches(path_str) {
                    return Some(AllowCheckResult::HighRisk {
                        matched_pattern: pattern.pattern().to_string(),
                        overrode_deny: true,
                    });
                }
            }
        }

        for path_str in candidates {
            for pattern in &self.high_risk_patterns {
                if pattern.matches(path_str) {
                    return Some(AllowCheckResult::HighRisk {
                        matched_pattern: pattern.pattern().to_string(),
                        overrode_deny: false,
                    });
                }
            }
        }

        None
    }

    pub fn is_high_risk(&self, target_path: &Path) -> bool {
        let candidates = self.normalize_candidates(target_path);
        candidates
            .iter()
            .any(|path_str| self.high_risk_patterns.iter().any(|p| p.matches(path_str)))
    }

    pub fn is_denied(&self, target_path: &Path) -> bool {
        let candidates = self.normalize_candidates(target_path);
        candidates.iter().any(|path_str| {
            self.capabilities
                .denied_paths
                .iter()
                .any(|p| p.matches(path_str))
        })
    }

    pub fn grant_credential(&mut self, target_path: &Path) {
        let key = Self::grant_key(target_path);
        let kind = if target_path.is_dir() {
            CredentialGrant::DirectoryTree
        } else {
            CredentialGrant::ExactFile
        };
        self.credential_grants.insert(key, kind);
    }

    pub fn has_credential_grant(&self, target_path: &Path) -> bool {
        let candidates = self.normalize_candidates(target_path);
        self.matches_credential_grant(&candidates)
    }

    pub fn credential_grants(&self) -> &HashMap<String, CredentialGrant> {
        &self.credential_grants
    }

    pub fn clear_credential_grants(&mut self) {
        self.credential_grants.clear();
    }

    /// Expands path access for the current session only (updated in `config` + `capabilities`
    /// for live inspection, never added to `persistent_config`).
    pub fn expand_allowed_path(&mut self, pattern_str: &str, op: PathOperation) {
        let pattern = PathPattern::new(pattern_str);
        match op {
            PathOperation::Read => {
                if !self.config.read_paths.contains(&pattern_str.to_string()) {
                    self.config.read_paths.push(pattern_str.to_string());
                    self.capabilities.read_paths.push(pattern);
                }
            }
            PathOperation::Write | PathOperation::Delete | PathOperation::CreateDir => {
                if !self.config.write_paths.contains(&pattern_str.to_string()) {
                    self.config.write_paths.push(pattern_str.to_string());
                    self.capabilities.write_paths.push(pattern);
                }
            }
            PathOperation::Execute => {}
        }
    }

    /// Builds a candidate persistent config adding `patterns` without session grants.
    pub fn stage_persistent_paths(
        &self,
        patterns: &[String],
        op: PathOperation,
    ) -> AllowListConfig {
        let mut cfg = self.persistent_config.clone();
        match op {
            PathOperation::Read => {
                for pat in patterns {
                    if !cfg.read_paths.contains(pat) {
                        cfg.read_paths.push(pat.clone());
                    }
                }
            }
            PathOperation::Write | PathOperation::Delete | PathOperation::CreateDir => {
                for pat in patterns {
                    if !cfg.write_paths.contains(pat) {
                        cfg.write_paths.push(pat.clone());
                    }
                }
            }
            PathOperation::Execute => {}
        }
        cfg
    }

    /// Commits persistent path patterns in memory after disk persistence succeeds.
    pub fn commit_persistent_paths(&mut self, patterns: &[String], op: PathOperation) {
        match op {
            PathOperation::Read => {
                for pat in patterns {
                    if !self.persistent_config.read_paths.contains(pat) {
                        self.persistent_config.read_paths.push(pat.clone());
                    }
                    if !self.config.read_paths.contains(pat) {
                        self.config.read_paths.push(pat.clone());
                        self.capabilities.read_paths.push(PathPattern::new(pat));
                    }
                }
            }
            PathOperation::Write | PathOperation::Delete | PathOperation::CreateDir => {
                for pat in patterns {
                    if !self.persistent_config.write_paths.contains(pat) {
                        self.persistent_config.write_paths.push(pat.clone());
                    }
                    if !self.config.write_paths.contains(pat) {
                        self.config.write_paths.push(pat.clone());
                        self.capabilities.write_paths.push(PathPattern::new(pat));
                    }
                }
            }
            PathOperation::Execute => {}
        }
    }

    pub fn config(&self) -> &AllowListConfig {
        &self.config
    }

    pub fn persistent_config(&self) -> &AllowListConfig {
        &self.persistent_config
    }

    fn matches_credential_grant(&self, candidates: &[String]) -> bool {
        for path_str in candidates {
            for (granted, kind) in &self.credential_grants {
                let hit = match kind {
                    CredentialGrant::ExactFile => path_str == granted,
                    CredentialGrant::DirectoryTree => {
                        path_str == granted
                            || (path_str.starts_with(granted.as_str())
                                && path_str.as_bytes().get(granted.len()) == Some(&b'/'))
                    }
                };
                if hit {
                    return true;
                }
            }
        }
        false
    }

    fn grant_key(target_path: &Path) -> String {
        let raw = target_path.to_string_lossy().replace('\\', "/");
        let trimmed = raw.trim_end_matches('/');
        if trimmed.is_empty() {
            "/".to_string()
        } else {
            trimmed.to_string()
        }
    }

    fn normalize_candidates(&self, path: &Path) -> Vec<String> {
        let mut candidates = Vec::new();

        let raw_str = path.to_string_lossy().replace('\\', "/");
        if !candidates.contains(&raw_str) {
            candidates.push(raw_str.clone());
        }

        if let Some(stripped) = raw_str.strip_prefix("./") {
            let s = stripped.to_string();
            if !candidates.contains(&s) {
                candidates.push(s);
            }
        }

        if let Ok(canonical) = path.canonicalize() {
            let canon_str = canonical.to_string_lossy().replace('\\', "/");
            if !candidates.contains(&canon_str) {
                candidates.push(canon_str);
            }
        } else if let Ok(current_dir) = std::env::current_dir() {
            let abs = current_dir.join(path);
            let abs_str = abs.to_string_lossy().replace('\\', "/");
            if !candidates.contains(&abs_str) {
                candidates.push(abs_str);
            }
        }

        candidates
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capability_kill_is_absolute() {
        let config = AllowListConfig {
            read_paths: vec!["/project/**".to_string()],
            can_delete: false,
            ..Default::default()
        };
        let allowlist = AllowList::from_config(config);

        let path = Path::new("/vault/keys.json");
        match allowlist.check_path(path, PathOperation::Delete) {
            AllowCheckResult::Denied { reason } => assert!(reason.contains("Deletion")),
            other => panic!("Expected absolute Denied, got {:?}", other),
        }
    }

    #[test]
    fn test_deny_match_routes_to_credential_gate() {
        let config = AllowListConfig {
            read_paths: vec!["/project/**".to_string()],
            write_paths: vec!["/project/**".to_string()],
            denied_paths: vec!["/project/.git/**".to_string()],
            high_risk_paths: vec![],
            ..Default::default()
        };

        let allowlist = AllowList::from_config(config);

        assert_eq!(
            allowlist.check_path(Path::new("/project/src/main.rs"), PathOperation::Read),
            AllowCheckResult::Allowed
        );

        match allowlist.check_path(Path::new("/project/.git/config"), PathOperation::Read) {
            AllowCheckResult::HighRisk {
                overrode_deny,
                matched_pattern,
            } => {
                assert!(overrode_deny);
                assert_eq!(matched_pattern, "/project/.git/**");
            }
            other => panic!("Expected HighRisk, got {:?}", other),
        }
    }

    #[test]
    fn test_deny_scanned_before_high_risk() {
        let config = AllowListConfig {
            read_paths: vec![],
            write_paths: vec![],
            denied_paths: vec!["/secure/**".to_string()],
            high_risk_paths: vec!["/secure/**".to_string()],
            ..Default::default()
        };
        let allowlist = AllowList::from_config(config);

        match allowlist.check_path(Path::new("/secure/db.sqlite"), PathOperation::Write) {
            AllowCheckResult::HighRisk { overrode_deny, .. } => assert!(overrode_deny),
            other => panic!("Expected HighRisk, got {:?}", other),
        }
    }

    #[test]
    fn test_out_of_scope_is_general_consent() {
        let config = AllowListConfig {
            read_paths: vec!["/project/src/**".to_string()],
            write_paths: vec![],
            denied_paths: vec![],
            high_risk_paths: vec!["/vault/**".to_string()],
            ..Default::default()
        };

        let allowlist = AllowList::from_config(config);

        assert_eq!(
            allowlist.check_path(Path::new("/var/log/app.log"), PathOperation::Read),
            AllowCheckResult::OutOfScope
        );

        assert_eq!(
            allowlist.check_path(Path::new("/vault/master.key"), PathOperation::Read),
            AllowCheckResult::HighRisk {
                matched_pattern: "/vault/**".to_string(),
                overrode_deny: false,
            }
        );
    }

    #[test]
    fn test_high_risk_checked_before_allowlist() {
        let config = AllowListConfig {
            read_paths: vec!["/vault/**".to_string(), "/workspace/**".to_string()],
            write_paths: vec!["/vault/**".to_string()],
            denied_paths: vec![],
            high_risk_paths: vec!["/vault/**".to_string(), "config/secrets/**".to_string()],
            ..Default::default()
        };

        let allowlist = AllowList::from_config(config);

        assert_eq!(
            allowlist.check_path(Path::new("/vault/secret_keys.json"), PathOperation::Read),
            AllowCheckResult::HighRisk {
                matched_pattern: "/vault/**".to_string(),
                overrode_deny: false,
            }
        );

        assert_eq!(
            allowlist.check_path(Path::new("/workspace/code.rs"), PathOperation::Read),
            AllowCheckResult::Allowed
        );
    }

    #[test]
    fn test_credential_grant_is_exact_path_only() {
        let mut allowlist = AllowList::from_config(AllowListConfig {
            read_paths: vec![],
            write_paths: vec![],
            denied_paths: vec!["/secure/**".to_string()],
            high_risk_paths: vec![],
            ..Default::default()
        });

        allowlist.grant_credential(Path::new("/secure/db.sqlite"));

        assert_eq!(
            allowlist.check_path(Path::new("/secure/db.sqlite"), PathOperation::Write),
            AllowCheckResult::Allowed
        );

        assert!(allowlist
            .check_path(Path::new("/secure/other.sqlite"), PathOperation::Write)
            .needs_credential());
    }

    #[test]
    fn test_directory_grant_covers_subtree() {
        let mut allowlist = AllowList::from_config(AllowListConfig {
            read_paths: vec![],
            write_paths: vec![],
            denied_paths: vec!["/secure/**".to_string()],
            high_risk_paths: vec![],
            ..Default::default()
        });

        allowlist
            .credential_grants
            .insert("/secure/inner".to_string(), CredentialGrant::DirectoryTree);

        assert_eq!(
            allowlist.check_path(Path::new("/secure/inner/file.txt"), PathOperation::Read),
            AllowCheckResult::Allowed
        );
        assert!(allowlist
            .check_path(Path::new("/secure/innerother.txt"), PathOperation::Read)
            .needs_credential());
    }

    #[test]
    fn test_grants_are_not_persisted() {
        let mut allowlist = AllowList::from_config(AllowListConfig {
            read_paths: vec!["/project/**".to_string()],
            denied_paths: vec!["/secure/**".to_string()],
            can_execute_shell: true,
            ..Default::default()
        });
        allowlist.grant_credential(Path::new("/secure/db.sqlite"));
        allowlist.expand_allowed_shell("echo session_only");
        allowlist.expand_allowed_path("/tmp/session/**", PathOperation::Read);

        let live_json = serde_json::to_string(allowlist.config()).unwrap();
        assert!(!live_json.contains("db.sqlite"));
        assert!(!live_json.contains("session_only"));

        let persistent_json = serde_json::to_string(allowlist.persistent_config()).unwrap();
        assert!(
            !persistent_json.contains("db.sqlite"),
            "credential grants must not reach persistent config JSON"
        );
        assert!(
            !persistent_json.contains("session_only"),
            "session shell approvals must not reach persistent config JSON"
        );
        assert!(
            !persistent_json.contains("/tmp/session"),
            "session path approvals must not reach persistent config JSON"
        );
    }

    #[test]
    fn test_shell_defaults_disabled_and_matches_exact_text() {
        let default_disabled = AllowList::from_config(AllowListConfig::default());
        assert!(matches!(
            default_disabled.check_shell("echo ok"),
            AllowCheckResult::Denied { .. }
        ));

        let omitted_json: AllowListConfig = serde_json::from_str("{}").unwrap();
        assert!(!omitted_json.can_execute_shell);

        let mut allowlist = AllowList::from_config(AllowListConfig {
            can_execute_shell: true,
            ..Default::default()
        });
        assert_eq!(
            allowlist.check_shell("echo ok"),
            AllowCheckResult::OutOfScope
        );

        allowlist.expand_allowed_shell("echo ok");
        assert_eq!(allowlist.check_shell("echo ok"), AllowCheckResult::Allowed);
        assert_eq!(
            allowlist.check_shell("echo ok "),
            AllowCheckResult::OutOfScope
        );
        assert_eq!(
            allowlist.check_shell("echo ok && id"),
            AllowCheckResult::OutOfScope
        );
    }
}
