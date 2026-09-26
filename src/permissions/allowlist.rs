use rullama_permission::{FilesystemCapabilities, PathPattern};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::path::Path;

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
    #[serde(default)]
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
            high_risk_paths: vec!["**/config/**".to_string()],
            follow_symlinks: false,
            access_hidden: false,
            max_write_size: Some(10 * 1024 * 1024),
            can_delete: true,
            can_create_dirs: true,
            require_password_for_high_risk: true,
        }
    }
}

/// The result of an allowlist evaluation against a target path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AllowCheckResult {
    /// Operation is permitted by in-scope allow pattern and not denied.
    Allowed,
    /// Path matches a strict deny-override rule (cannot be bypassed by user prompt).
    Denied { reason: String },
    /// Path is out of scope; requires human operator consent.
    OutOfScope { is_high_risk: bool },
}

/// Core AllowList policy structure wrapping `rullama_permission` capabilities.
#[derive(Debug, Clone)]
pub struct AllowList {
    pub capabilities: FilesystemCapabilities,
    pub high_risk_patterns: Vec<PathPattern>,
    config: AllowListConfig,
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
        }
    }

    /// Load configuration from a JSON file.
    pub fn load_from_file(path: impl AsRef<Path>) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let content = fs::read_to_string(path)?;
        let config: AllowListConfig = serde_json::from_str(&content)?;
        Ok(Self::from_config(config))
    }

    /// Persist current configuration back to a JSON file.
    pub fn save_to_file(&self, path: impl AsRef<Path>) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let json = serde_json::to_string_pretty(&self.config)?;
        fs::write(path, json)?;
        Ok(())
    }

    /// Check a target path and operation.
    ///
    /// CRITICAL INVARIANT: `denied_paths` ALWAYS take precedence over `allowed_paths`.
    pub fn check_path(&self, target_path: &Path, op: PathOperation) -> AllowCheckResult {
        // Enforce basic capability permissions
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

        // 1. Strict Deny Precedence Check
        for path_str in &normalized_paths {
            for denied_pattern in &self.capabilities.denied_paths {
                if denied_pattern.matches(path_str) {
                    return AllowCheckResult::Denied {
                        reason: format!(
                            "Path '{}' matches explicit deny-override pattern '{}'",
                            path_str,
                            denied_pattern.pattern()
                        ),
                    };
                }
            }
        }

        // 2. Allowlist Check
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
            // Out of scope; check if high-risk
            let is_high_risk = self.is_high_risk_candidates(&normalized_paths);
            AllowCheckResult::OutOfScope { is_high_risk }
        }
    }

    /// Expand the allowed path set at runtime for this session.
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

    /// Check if any candidate representation matches high risk patterns.
    fn is_high_risk_candidates(&self, candidates: &[String]) -> bool {
        for path_str in candidates {
            for pattern in &self.high_risk_patterns {
                if pattern.matches(path_str) {
                    return true;
                }
            }
        }
        false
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

    /// Get current configuration reference.
    pub fn config(&self) -> &AllowListConfig {
        &self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_denied_takes_precedence_over_allowed() {
        let config = AllowListConfig {
            read_paths: vec!["/project/**".to_string()],
            write_paths: vec!["/project/**".to_string()],
            denied_paths: vec!["/project/.git/**".to_string(), "**/secret.txt".to_string()],
            high_risk_paths: vec![],
            ..Default::default()
        };

        let allowlist = AllowList::from_config(config);

        // In-scope allowed file
        let allowed_file = Path::new("/project/src/main.rs");
        assert_eq!(
            allowlist.check_path(allowed_file, PathOperation::Read),
            AllowCheckResult::Allowed
        );

        // In-scope file matching deny rule MUST be Denied
        let denied_file = Path::new("/project/.git/config");
        match allowlist.check_path(denied_file, PathOperation::Read) {
            AllowCheckResult::Denied { reason } => {
                assert!(reason.contains("explicit deny-override"));
            }
            other => panic!("Expected Denied, got {:?}", other),
        }

        let secret_file = Path::new("/project/secret.txt");
        match allowlist.check_path(secret_file, PathOperation::Write) {
            AllowCheckResult::Denied { .. } => {}
            other => panic!("Expected Denied, got {:?}", other),
        }
    }

    #[test]
    fn test_out_of_scope_detection() {
        let config = AllowListConfig {
            read_paths: vec!["/project/src/**".to_string()],
            write_paths: vec![],
            denied_paths: vec![],
            high_risk_paths: vec!["/etc/**".to_string()],
            ..Default::default()
        };

        let allowlist = AllowList::from_config(config);

        // Out of scope normal
        let external_file = Path::new("/var/log/app.log");
        assert_eq!(
            allowlist.check_path(external_file, PathOperation::Read),
            AllowCheckResult::OutOfScope { is_high_risk: false }
        );

        // Out of scope high risk
        let high_risk_file = Path::new("/etc/hosts");
        assert_eq!(
            allowlist.check_path(high_risk_file, PathOperation::Read),
            AllowCheckResult::OutOfScope { is_high_risk: true }
        );
    }
}
