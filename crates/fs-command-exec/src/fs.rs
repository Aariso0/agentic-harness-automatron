///Purpose
///Implements workspace-confined read_file, write_file, and list_directory operations with bounded memory usage and symlink-escape resistance.
use crate::{ExecError, ExecOutcome, FileReadResult};
use cap_std::ambient_authority;
use cap_std::fs::{Dir, Metadata, OpenOptions};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

/// Maximum bytes returned by `read_file` (5 MiB).
const MAX_READ_BYTES: usize = 5 * 1024 * 1024;

/// Validates `target` as a strictly relative path inside the workspace and normalizes `.` / `..`.
pub(crate) fn normalize_relative_path(target: &str) -> ExecOutcome<PathBuf> {
    if target.is_empty() {
        return Err(ExecError::PolicyBlocked {
            rule: "Empty path is not allowed.".to_string(),
        });
    }

    let path = Path::new(target);
    if path.is_absolute() {
        return Err(ExecError::PolicyBlocked {
            rule: format!(
                "Path traversal blocked. '{}' must be relative to workspace.",
                target
            ),
        });
    }

    let mut segments = Vec::new();
    for comp in path.components() {
        match comp {
            Component::Normal(seg) => segments.push(seg),
            Component::CurDir => {}
            Component::ParentDir => {
                if segments.pop().is_none() {
                    return Err(ExecError::PolicyBlocked {
                        rule: format!(
                            "Path traversal blocked. '{}' escapes the workspace.",
                            target
                        ),
                    });
                }
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(ExecError::PolicyBlocked {
                    rule: format!(
                        "Path traversal blocked. '{}' contains non-relative prefix.",
                        target
                    ),
                });
            }
        }
    }

    let mut normalized = PathBuf::new();
    for seg in segments {
        normalized.push(seg);
    }
    Ok(normalized)
}

fn open_workspace_dir(workspace_root: &Path) -> ExecOutcome<Dir> {
    Dir::open_ambient_dir(workspace_root, ambient_authority()).map_err(|e| ExecError::Io {
        path: workspace_root.to_string_lossy().to_string(),
        message: format!("Failed to open workspace root: {}", e),
    })
}

/// Opens a single directory component without following symlinks (relative or absolute),
/// verifying that the opened handle matches the pre-open `symlink_metadata` identity.
pub(crate) fn open_dir_nofollow(parent: &Dir, seg: &Path) -> std::io::Result<Dir> {
    let expected = parent.symlink_metadata(seg)?;
    if expected.file_type().is_symlink() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("Symlink blocked at '{}'", seg.display()),
        ));
    }
    if !expected.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("'{}' is not a directory", seg.display()),
        ));
    }

    let opened = parent.open_dir(seg)?;
    let actual = opened.dir_metadata()?;
    if !same_dir_identity(&expected, &actual) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!(
                "Directory identity changed during open at '{}'",
                seg.display()
            ),
        ));
    }
    Ok(opened)
}

#[cfg(unix)]
fn same_dir_identity(a: &Metadata, b: &Metadata) -> bool {
    use cap_std::fs::MetadataExt;
    a.dev() == b.dev() && a.ino() == b.ino()
}

#[cfg(windows)]
fn same_dir_identity(a: &Metadata, b: &Metadata) -> bool {
    use cap_std::fs::MetadataExt;
    a.creation_time() == b.creation_time() && a.file_attributes() == b.file_attributes()
}

#[cfg(not(any(unix, windows)))]
fn same_dir_identity(_a: &Metadata, _b: &Metadata) -> bool {
    true
}

fn map_cap_err(path: &Path, err: std::io::Error) -> ExecError {
    ExecError::Io {
        path: path.to_string_lossy().to_string(),
        message: err.to_string(),
    }
}

/// Safely reads up to `MAX_READ_BYTES` from a workspace-confined regular file without
/// following symlinks or blocking on special files such as FIFOs.
pub(crate) async fn read_file(
    workspace_root: &Path,
    rel_path: &Path,
) -> ExecOutcome<FileReadResult> {
    if rel_path.as_os_str().is_empty() {
        return Err(ExecError::PolicyBlocked {
            rule: "Target path must name a file, not the workspace root.".to_string(),
        });
    }

    let root = workspace_root.to_path_buf();
    let rel = rel_path.to_path_buf();

    tokio::task::spawn_blocking(move || read_file_blocking(&root, &rel))
        .await
        .map_err(|e| ExecError::Internal {
            message: format!("Blocking read task failed: {}", e),
        })?
}

fn read_file_blocking(workspace_root: &Path, rel_path: &Path) -> ExecOutcome<FileReadResult> {
    let mut current_dir = open_workspace_dir(workspace_root)?;
    let file_name = rel_path
        .file_name()
        .ok_or_else(|| ExecError::PolicyBlocked {
            rule: "Target path has no file name.".to_string(),
        })?;

    if let Some(parent) = rel_path.parent() {
        for comp in parent.components() {
            if let Component::Normal(seg) = comp {
                let seg_path = Path::new(seg);
                current_dir = open_dir_nofollow(&current_dir, seg_path)
                    .map_err(|e| map_cap_err(seg_path, e))?;
            }
        }
    }

    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt;
        // O_NONBLOCK prevents hanging on FIFOs with no writer; O_NOFOLLOW rejects symlinks.
        opts.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    }

    let file = current_dir
        .open_with(Path::new(file_name), &opts)
        .map_err(|e| map_cap_err(rel_path, e))?;

    let meta = file.metadata().map_err(|e| map_cap_err(rel_path, e))?;
    if !meta.is_file() {
        return Err(ExecError::Io {
            path: rel_path.to_string_lossy().to_string(),
            message: "Target is not a regular file".to_string(),
        });
    }

    let mut buf = Vec::new();
    let mut limited = file.take((MAX_READ_BYTES + 1) as u64);
    limited
        .read_to_end(&mut buf)
        .map_err(|e| map_cap_err(rel_path, e))?;

    let truncated = buf.len() > MAX_READ_BYTES;
    if truncated {
        buf.truncate(MAX_READ_BYTES);
    }

    Ok(FileReadResult {
        byte_count: buf.len(),
        content: buf,
        truncated,
    })
}

/// Safely writes `data` to a workspace-confined regular file without following symlinks
/// or blocking on special files such as FIFOs.
pub(crate) async fn write_file(
    workspace_root: &Path,
    rel_path: &Path,
    data: &[u8],
) -> ExecOutcome<()> {
    if rel_path.as_os_str().is_empty() {
        return Err(ExecError::PolicyBlocked {
            rule: "Target path must name a file, not the workspace root.".to_string(),
        });
    }

    let root = workspace_root.to_path_buf();
    let rel = rel_path.to_path_buf();
    let owned_data = data.to_vec();

    tokio::task::spawn_blocking(move || write_file_blocking(&root, &rel, &owned_data))
        .await
        .map_err(|e| ExecError::Internal {
            message: format!("Blocking write task failed: {}", e),
        })?
}

fn write_file_blocking(workspace_root: &Path, rel_path: &Path, data: &[u8]) -> ExecOutcome<()> {
    let mut current_dir = open_workspace_dir(workspace_root)?;

    let file_name = rel_path
        .file_name()
        .ok_or_else(|| ExecError::PolicyBlocked {
            rule: "Target path has no file name.".to_string(),
        })?;

    if let Some(parent) = rel_path.parent() {
        for comp in parent.components() {
            if let Component::Normal(seg) = comp {
                let seg_path = Path::new(seg);
                match current_dir.create_dir(seg_path) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(e) => return Err(map_cap_err(seg_path, e)),
                }
                current_dir = open_dir_nofollow(&current_dir, seg_path)
                    .map_err(|e| map_cap_err(seg_path, e))?;
            }
        }
    }

    let mut opts = OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt;
        // O_NONBLOCK prevents hanging on FIFOs with no reader (ENXIO); O_NOFOLLOW rejects symlinks.
        opts.custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW);
    }

    let mut file = current_dir
        .open_with(Path::new(file_name), &opts)
        .map_err(|e| map_cap_err(rel_path, e))?;

    let meta = file.metadata().map_err(|e| map_cap_err(rel_path, e))?;
    if !meta.is_file() {
        return Err(ExecError::Io {
            path: rel_path.to_string_lossy().to_string(),
            message: "Target is not a regular file".to_string(),
        });
    }

    file.write_all(data).map_err(|e| map_cap_err(rel_path, e))?;
    file.flush().map_err(|e| map_cap_err(rel_path, e))?;

    Ok(())
}

/// Safely lists sorted UTF-8 entry names in a workspace-confined directory.
pub(crate) async fn list_directory(
    workspace_root: &Path,
    rel_path: &Path,
) -> ExecOutcome<Vec<String>> {
    let root = workspace_root.to_path_buf();
    let rel = rel_path.to_path_buf();

    tokio::task::spawn_blocking(move || list_directory_blocking(&root, &rel))
        .await
        .map_err(|e| ExecError::Internal {
            message: format!("Blocking list_directory task failed: {}", e),
        })?
}

fn list_directory_blocking(workspace_root: &Path, rel_path: &Path) -> ExecOutcome<Vec<String>> {
    let mut target_dir = open_workspace_dir(workspace_root)?;
    for comp in rel_path.components() {
        if let Component::Normal(seg) = comp {
            let seg_path = Path::new(seg);
            target_dir =
                open_dir_nofollow(&target_dir, seg_path).map_err(|e| map_cap_err(seg_path, e))?;
        }
    }

    let entries = target_dir.entries().map_err(|e| map_cap_err(rel_path, e))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| map_cap_err(rel_path, e))?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|os| ExecError::Io {
                path: rel_path.to_string_lossy().to_string(),
                message: format!("Directory entry name is not valid UTF-8: {:?}", os),
            })?;
        names.push(name);
    }
    names.sort();
    Ok(names)
}
