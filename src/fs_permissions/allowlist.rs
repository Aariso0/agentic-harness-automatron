use rullama_permission::{FilesystemCapabilities, PathPattern};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::Path;

/// File-name extensions that always denote credential material.
const SECRET_SUFFIXES: &[&str] = &[
    "key", "pem", "p12", "pfx", "jks", "keystore", "ppk", "asc", "kdbx", "ovpn",
];

/// Exact file names that always denote credential material.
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

/// Private-key basenames matched with any trailing suffix except `.pub`.
const SECRET_KEY_BASENAMES: &[&str] = &["id_rsa"];

/// Whether `target_path` names credential material itself.
///
/// This is the second half of the absolute policy floor (the first half being
/// `rullama_permission::PolicyEngine`). It is deliberately **not**
/// configurable: no entry in `config/permissions.json` can widen or narrow it,
/// and no credential — however valid — releases it. Handing an agent a private
/// key would defeat the Credential Gate entirely, because that key is the very
/// thing the gate exists to protect.
///
/// Public counterparts are deliberately absent: `.pub` and `.crt` are
/// publishable, so they stay reachable through the normal tiers.
pub fn is_credential_material(target_path: &Path) -> bool {
    let Some(name) = target_path.file_name().and_then(|n| n.to_str()) else {
        // No usable final component (e.g. `/`, `..`, or non-UTF-8): not a
        // secret file name, so the normal tiers decide.
        return false;
    };
    let lower = name.to_ascii_lowercase();

    // `.env` and `.env.*`. The engine already blocks these; repeated here so the
    // floor cannot weaken if engine defaults ever change.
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

    // Suffix match on the final extension only, so `key` does not swallow
    // `monkey.png` and `pem` does not swallow `readme.pem.md`.
    match lower.rsplit_once('.') {
        Some((_stem, ext)) => SECRET_SUFFIXES.contains(&ext),
        None => false,
    }
}

/// The type of filesystem operation being evaluated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathOperation {
    Read,
    Write,
    Delete,
    CreateDir,
}

impl fmt::Display for PathOperation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PathOperation::Read => write!(f, "read"),
            PathOperation::Write => write!(f, "write"),
            PathOperation::Delete => write!(f, "delete"),
            PathOperation::CreateDir => write!(f, "create_dir"),
        }
    }
}

/// Serializable configuration matching `config/permissions.json`.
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
    /// Master switch for the Credential Gate on `high_risk_paths` matches.
    ///
    /// When `false`, high-risk paths fall back to the Tier 1 General Consent Gate.
    /// Matches against `denied_paths` always require a credential regardless of
    /// this flag.
    #[serde(default = "default_true")]
    pub require_password_for_high_risk: bool,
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
        }
    }
}

/// A session-scoped unlock created by a successful Credential Gate validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CredentialGrant {
    /// Exactly this file path was unlocked. Siblings stay locked.
    ExactFile,
    /// This directory and everything beneath it was unlocked.
    DirectoryTree,
}

/// The result of an allowlist evaluation against a target path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AllowCheckResult {
    /// Permitted by an in-scope allow pattern or by a session credential grant.
    Allowed,
    /// ABSOLUTE deny: a filesystem capability is globally disabled.
    ///
    /// This is the only non-promptable outcome in this enum. It is never
    /// overridable by a credential or by operator consent.
    Denied { reason: String },
    /// Tier 2 — Credential Gate.
    ///
    /// The path matched `denied_paths` or `high_risk_paths` and therefore bypasses
    /// the Tier 1 General Consent Gate. A valid credential from the secret manager
    /// is required before access is granted.
    HighRisk {
        /// The configured pattern that triggered the credential requirement.
        matched_pattern: String,
        /// `true` when the match came from `denied_paths`, i.e. the credential is
        /// being used to override an explicit deny-override rule for this session.
        overrode_deny: bool,
    },
    /// Tier 1 — out of scope and unrestricted; requires general operator consent.
    OutOfScope,
}

impl AllowCheckResult {
    /// Whether this result routes to the Tier 2 Credential Gate.
    pub fn needs_credential(&self) -> bool {
        matches!(self, AllowCheckResult::HighRisk { .. })
    }
}

/// Core AllowList policy structure wrapping `rullama_permission` capabilities.
#[derive(Debug, Clone)]
pub struct AllowList {
    pub capabilities: FilesystemCapabilities,
    pub high_risk_patterns: Vec<PathPattern>,
    config: AllowListConfig,
    /// Session-only Credential Gate unlocks, keyed by the granted path.
    ///
    /// Deliberately NOT part of `AllowListConfig`, so it is never serialized back
    /// into `config/permissions.json`. Factory config stays factory config; these
    /// grants live and die with the process.
    credential_grants: HashMap<String, CredentialGrant>,
}

impl AllowList {
    /// Create an `AllowList` from configuration.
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

        Self {
            capabilities,
            high_risk_patterns,
            config,
            credential_grants: HashMap::new(),
        }
    }

    /// Load configuration from a JSON file.
    pub fn load_from_file(path: impl AsRef<Path>) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let content = fs::read_to_string(path)?;
        let config: AllowListConfig = serde_json::from_str(&content)?;
        Ok(Self::from_config(config))
    }

    /// Persist current configuration back to a JSON file.
    ///
    /// Session credential grants are intentionally excluded.
    pub fn save_to_file(&self, path: impl AsRef<Path>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let json = serde_json::to_string_pretty(&self.config)?;
        fs::write(path, json)?;
        Ok(())
    }

    /// Check a target path and operation.
    ///
    /// Note: this covers tiers 1-5 only. The absolute floor (tier 0 — the
    /// policy engine plus [`is_credential_material`]) is applied by
    /// [`crate::FsPermissionGate::check_permission`], because it must precede
    /// the credential-grant lookup below.
    ///
    /// Evaluation order (see `modules/fs-permission-gate.md` → Policy Enforcement Tiers):
    /// 1. Capability kill-switch — absolute, never promptable.
    /// 2. Session credential grant — honours a path already unlocked this session.
    /// 3. `denied_paths` scan — routes to the Credential Gate as a deny-override.
    /// 4. `high_risk_paths` scan — routes to the Credential Gate.
    /// 5. Allowlist — in-scope grant, else `OutOfScope` for general consent.
    pub fn check_path(&self, target_path: &Path, op: PathOperation) -> AllowCheckResult {
        // 1. Capability kill-switch (absolute).
        match op {
            PathOperation::Delete if !self.capabilities.can_delete => {
                return AllowCheckResult::Denied {
                    reason: "Deletion operations are globally forbidden by capability configuration".into(),
                };
            }
            PathOperation::CreateDir if !self.capabilities.can_create_dirs => {
                return AllowCheckResult::Denied {
                    reason: "Directory creation is globally forbidden by capability configuration".into(),
                };
            }
            _ => {}
        }

        let normalized_paths = self.normalize_candidates(target_path);

        // 2. Already unlocked by a valid credential earlier in this session.
        //    Checked BEFORE the restricted scan: a grant is a cached
        //    authorization, so re-prompting would make it useless.
        if self.matches_credential_grant(&normalized_paths) {
            return AllowCheckResult::Allowed;
        }

        // 3 & 4. Restricted-path scan. `denied_paths` is scanned first so that a
        // path matching both sets is classified as the stricter deny-override.
        if let Some(restricted) = self.scan_restricted(&normalized_paths) {
            return restricted;
        }

        // 5. Allowlist check (Tier 1 in-scope).
        let mut allowed = false;
        for path_str in &normalized_paths {
            let patterns = match op {
                PathOperation::Read => &self.capabilities.read_paths,
                PathOperation::Write | PathOperation::Delete | PathOperation::CreateDir => {
                    &self.capabilities.write_paths
                }
            };

            for pattern in patterns {
                if pattern.matches(path_str) {
                    allowed = true;
                    break;
                }
            }
            if allowed {
                break;
            }
        }

        if allowed {
            AllowCheckResult::Allowed
        } else {
            AllowCheckResult::OutOfScope
        }
    }

    /// Scan candidates against `denied_paths` then `high_risk_paths`.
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

    /// Whether the path matches a `high_risk_paths` pattern specifically.
    ///
    /// Does not consider `denied_paths`; use [`AllowList::check_path`] for the
    /// full tier decision.
    pub fn is_high_risk(&self, target_path: &Path) -> bool {
        let candidates = self.normalize_candidates(target_path);
        candidates
            .iter()
            .any(|path_str| self.high_risk_patterns.iter().any(|p| p.matches(path_str)))
    }

    /// Whether the path matches a `denied_paths` pattern specifically.
    pub fn is_denied(&self, target_path: &Path) -> bool {
        let candidates = self.normalize_candidates(target_path);
        candidates
            .iter()
            .any(|path_str| self.capabilities.denied_paths.iter().any(|p| p.matches(path_str)))
    }

    /// Record a session-scoped Credential Gate unlock.
    ///
    /// Scope rule: a file grant covers ONLY that exact file, never its parent
    /// directory glob. A directory grant covers the directory and its subtree.
    pub fn grant_credential(&mut self, target_path: &Path) {
        let key = Self::grant_key(target_path);
        let kind = if target_path.is_dir() {
            CredentialGrant::DirectoryTree
        } else {
            CredentialGrant::ExactFile
        };
        self.credential_grants.insert(key, kind);
    }

    /// Whether a session credential grant already covers this path.
    pub fn has_credential_grant(&self, target_path: &Path) -> bool {
        let candidates = self.normalize_candidates(target_path);
        self.matches_credential_grant(&candidates)
    }

    /// Read-only view of the session credential grants.
    pub fn credential_grants(&self) -> &HashMap<String, CredentialGrant> {
        &self.credential_grants
    }

    /// Drop every session credential grant (kill-switch / scope reset).
    pub fn clear_credential_grants(&mut self) {
        self.credential_grants.clear();
    }

    /// Expand the allowed path set at runtime for this session.
    ///
    /// Only the Tier 1 General Consent Gate may call this. Credential Gate
    /// grants must use [`AllowList::grant_credential`] instead.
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
        }
    }

    /// Access the underlying configuration.
    pub fn config(&self) -> &AllowListConfig {
        &self.config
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

    /// Returns multiple candidate string representations of a path to support glob matching.
    fn normalize_candidates(&self, path: &Path) -> Vec<String> {
        let mut candidates = Vec::new();

        let raw_str = path.to_string_lossy().replace('\\', "/");
        if !candidates.contains(&raw_str) {
            candidates.push(raw_str.clone());
        }

        // Strip leading ./
        if let Some(stripped) = raw_str.strip_prefix("./") {
            let s = stripped.to_string();
            if !candidates.contains(&s) {
                candidates.push(s);
            }
        }

        // Canonicalized if exists
        if let Ok(canonical) = path.canonicalize() {
            let canon_str = canonical.to_string_lossy().replace('\\', "/");
            if !candidates.contains(&canon_str) {
                candidates.push(canon_str);
            }
        } else {
            // Absolute path fallback
            if let Ok(current_dir) = std::env::current_dir() {
                let abs = current_dir.join(path);
                let abs_str = abs.to_string_lossy().replace('\\', "/");
                if !candidates.contains(&abs_str) {
                    candidates.push(abs_str);
                }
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

        // Even a high-risk path cannot be unlocked when the capability is off.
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

        // In-scope allowed file
        assert_eq!(
            allowlist.check_path(Path::new("/project/src/main.rs"), PathOperation::Read),
            AllowCheckResult::Allowed
        );

        // Deny match -> Credential Gate, flagged as a deny-override
        match allowlist.check_path(Path::new("/project/.git/config"), PathOperation::Read) {
            AllowCheckResult::HighRisk { overrode_deny, matched_pattern } => {
                assert!(overrode_deny);
                assert_eq!(matched_pattern, "/project/.git/**");
            }
            other => panic!("Expected HighRisk, got {:?}", other),
        }
    }

    #[test]
    fn test_deny_scanned_before_high_risk() {
        // A path matching both sets must be classified as the stricter deny-override.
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

        // Unrestricted out-of-scope -> Tier 1 General Consent Gate
        assert_eq!(
            allowlist.check_path(Path::new("/var/log/app.log"), PathOperation::Read),
            AllowCheckResult::OutOfScope
        );

        // High-risk -> Tier 2 Credential Gate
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

        // In read_paths, but high-risk must win: Credential Gate first.
        assert_eq!(
            allowlist.check_path(Path::new("/vault/secret_keys.json"), PathOperation::Read),
            AllowCheckResult::HighRisk {
                matched_pattern: "/vault/**".to_string(),
                overrode_deny: false,
            }
        );

        // Standard allowed file, no restricted match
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

        // The granted file itself is now allowed...
        assert_eq!(
            allowlist.check_path(Path::new("/secure/db.sqlite"), PathOperation::Write),
            AllowCheckResult::Allowed
        );

        // ...but its SIBLING must stay behind the Credential Gate.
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

        // Path does not exist on disk, so grant it explicitly as a tree.
        allowlist
            .credential_grants
            .insert("/secure/inner".to_string(), CredentialGrant::DirectoryTree);

        assert_eq!(
            allowlist.check_path(Path::new("/secure/inner/file.txt"), PathOperation::Read),
            AllowCheckResult::Allowed
        );
        // Prefix must be a real path boundary, not a string prefix.
        assert!(allowlist
            .check_path(Path::new("/secure/innerother.txt"), PathOperation::Read)
            .needs_credential());
    }

    #[test]
    fn test_grants_are_not_persisted() {
        let mut allowlist = AllowList::from_config(AllowListConfig {
            read_paths: vec!["/project/**".to_string()],
            denied_paths: vec!["/secure/**".to_string()],
            ..Default::default()
        });
        allowlist.grant_credential(Path::new("/secure/db.sqlite"));
        assert!(!allowlist.credential_grants().is_empty());

        let json = serde_json::to_string(allowlist.config()).unwrap();
        assert!(!json.contains("db.sqlite"), "session grants must not reach config JSON");
    }
}
