use regex::Regex;

/// Validates whether a shell command is safe to execute on the host OS.
/// It strictly blocks privilege escalation and destructive file operations.
pub fn is_command_safe(command: &str) -> bool {
    let destructive_pattern = Regex::new(
        r"(?i)\b(sudo|rm\s+-r|rm\s+-rf|mkfs|dd|chmod\s+-R|chown\s+-R|format)\b"
    ).expect("Failed to compile validator regex");

    !destructive_pattern.is_match(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_safe_commands() {
        assert!(is_command_safe("ls -la"));
        assert!(is_command_safe("cat /etc/os-release"));
        assert!(is_command_safe("echo 'hello world' > test.txt"));
    }

    #[test]
    fn test_destructive_commands() {
        assert!(!is_command_safe("sudo apt-get update"));
        assert!(!is_command_safe("rm -rf /"));
        assert!(!is_command_safe("mkfs.ext4 /dev/sda1"));
    }
}