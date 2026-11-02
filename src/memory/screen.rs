/// Write-side secret screen.
/// Refuses content containing:
/// 1. PEM private-key headers (e.g. `-----BEGIN PRIVATE KEY-----`)
/// 2. Bearer tokens (e.g. `Bearer <token>`)
///
/// Per specification: fixed two-pattern set, no entropy scanning.
pub fn contains_credential_material(content: &str) -> bool {
    // 1. PEM private-key header
    if content.contains("-----BEGIN") && content.contains("PRIVATE KEY-----") {
        return true;
    }

    // Check specific variants
    if content.contains("-----BEGIN RSA PRIVATE KEY-----")
        || content.contains("-----BEGIN EC PRIVATE KEY-----")
        || content.contains("-----BEGIN OPENSSH PRIVATE KEY-----")
        || content.contains("-----BEGIN ENCRYPTED PRIVATE KEY-----")
        || content.contains("-----BEGIN DSA PRIVATE KEY-----")
    {
        return true;
    }

    // 2. Bearer token pattern
    if content.contains("Bearer ") || content.contains("bearer ") || content.contains("BEARER ") {
        // Confirm there is content following the Bearer prefix
        for line in content.lines() {
            let trimmed = line.trim();
            if let Some(pos) = trimmed.to_lowercase().find("bearer ") {
                let after = &trimmed[pos + 7..].trim();
                if !after.is_empty() {
                    return true;
                }
            }
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pem_private_keys_refused() {
        assert!(contains_credential_material("-----BEGIN PRIVATE KEY-----\nMIIEvgIBADANBgkq..."));
        assert!(contains_credential_material("-----BEGIN RSA PRIVATE KEY-----\nMIIEogIBAAKCAQ..."));
        assert!(contains_credential_material("-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNza..."));
    }

    #[test]
    fn test_bearer_token_refused() {
        assert!(contains_credential_material("Authorization: Bearer eyJhbGciOiJIUzI1Ni..."));
        assert!(contains_credential_material("token: bearer secret_token_value_123"));
    }

    #[test]
    fn test_normal_notes_allowed() {
        assert!(!contains_credential_material("Project Alpha architecture notes"));
        assert!(!contains_credential_material("The bearing was calibrated to 5mm."));
    }
}
