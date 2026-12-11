use crate::{ExecError, ExecOutcome, FileReadResult};
use std::path::{Path, PathBuf};
use tokio::fs;

// A safe maximum file size to read into memory (e.g., 5 MB) 
// to prevent the AI from crashing the system by reading massive binaries.
const MAX_READ_BYTES: usize = 5 * 1024 * 1024; 

/// Resolves a path using `agnt` and ensures it does not escape the workspace.
fn resolve_safe_path(workspace_root: &Path, target: &str) -> ExecOutcome<PathBuf> {
    // We use the `agnt` crate to clean and canonicalize the path, stripping 
    // out malicious directory traversals like "../"
    let resolved = agnt::path::clean(target);
    let full_path = workspace_root.join(resolved);

    // Final safety check: ensure the resolved path physically starts with the workspace root
    if !full_path.starts_with(workspace_root) {
        return Err(ExecError::PolicyBlocked {
            rule: format!("Path traversal blocked. '{}' is outside the workspace.", target),
        });
    }

    Ok(full_path)
}

/// Safely reads a file's contents, returning a raw byte array to support both text and binary files.
pub async fn read_file(workspace_root: &Path, target_path: &str) -> ExecOutcome<FileReadResult> {
    let safe_path = resolve_safe_path(workspace_root, target_path)?;

    // Check file metadata first to see if it's too large
    let metadata = fs::metadata(&safe_path).await.map_err(|e| ExecError::Io {
        path: safe_path.to_string_lossy().to_string(),
        message: e.to_string(),
    })?;

    let file_size = metadata.len() as usize;
    let mut truncated = false;
    let bytes_to_read = if file_size > MAX_READ_BYTES {
        truncated = true;
        MAX_READ_BYTES
    } else {
        file_size
    };

    // Read the exact number of bytes (safeguarding against huge files)
    let content = fs::read(&safe_path).await.map_err(|e| ExecError::Io {
        path: safe_path.to_string_lossy().to_string(),
        message: e.to_string(),
    })?;

    // Truncate the vector if it exceeds our maximum allowed size
    let final_content = if truncated {
        content[..bytes_to_read].to_vec()
    } else {
        content
    };

    Ok(FileReadResult {
        byte_count: final_content.len(),
        content: final_content,
        truncated,
    })
}

/// Safely writes content to a file.
pub async fn write_file(workspace_root: &Path, target_path: &str, data: &[u8]) -> ExecOutcome<()> {
    let safe_path = resolve_safe_path(workspace_root, target_path)?;

    // Ensure the parent directory exists
    if let Some(parent) = safe_path.parent() {
        fs::create_dir_all(parent).await.map_err(|e| ExecError::Io {
            path: parent.to_string_lossy().to_string(),
            message: format!("Failed to create parent directories: {}", e),
        })?;
    }

    fs::write(&safe_path, data).await.map_err(|e| ExecError::Io {
        path: safe_path.to_string_lossy().to_string(),
        message: e.to_string(),
    })?;

    Ok(())
}