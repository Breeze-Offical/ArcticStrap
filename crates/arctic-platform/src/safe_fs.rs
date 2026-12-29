//! Safe filesystem helpers enforcing containment, symlink refusal, and atomic writes.
//!
//! All helpers are implemented in 100% safe Rust under the workspace's
//! `unsafe_code = "forbid"` policy.

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use arctic_core::{ArcticError, Result};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Ensures `path` is an absolute path and not a symbolic link / reparse point.
pub fn reject_symlink(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(ArcticError::Security(format!(
                    "refusing to operate on symbolic link '{}'",
                    path.display()
                )));
            }
            Ok(())
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(ArcticError::Io(err)),
    }
}

/// Ensures an absolute directory exists and is not a symbolic link.
pub fn ensure_dir(path: &Path) -> Result<()> {
    if !path.is_absolute() {
        return Err(ArcticError::Security(format!(
            "directory path must be absolute: '{}'",
            path.display()
        )));
    }
    reject_symlink(path)?;
    if path.exists() {
        let meta = fs::metadata(path)?;
        if !meta.is_dir() {
            return Err(ArcticError::Platform(format!(
                "expected directory at '{}', found non-directory",
                path.display()
            )));
        }
        return Ok(());
    }
    fs::create_dir_all(path)?;
    Ok(())
}

/// Verifies that `child` resides strictly inside `root` both lexically and,
/// when both paths exist on disk, after canonicalization (guarding against
/// symlinks and NTFS junctions that escape `root`).
pub fn ensure_child_within(root: &Path, child: &Path) -> Result<PathBuf> {
    if !root.is_absolute() || !child.is_absolute() {
        return Err(ArcticError::Security(
            "root and child paths must both be absolute".to_string(),
        ));
    }
    if !child.starts_with(root) || child == root {
        return Err(ArcticError::Security(format!(
            "path '{}' escapes root '{}'",
            child.display(),
            root.display()
        )));
    }

    reject_symlink(root)?;
    reject_symlink(child)?;

    if root.exists() && child.exists() {
        let canon_root = fs::canonicalize(root)?;
        let canon_child = fs::canonicalize(child)?;
        if !canon_child.starts_with(&canon_root) || canon_child == canon_root {
            return Err(ArcticError::Security(format!(
                "canonical path '{}' escapes canonical root '{}'",
                canon_child.display(),
                canon_root.display()
            )));
        }
        return Ok(canon_child);
    }

    Ok(child.to_path_buf())
}

/// Reads a regular file while refusing symlinks and enforcing a strict byte limit.
pub fn read_bounded(path: &Path, max_bytes: u64) -> Result<Vec<u8>> {
    if !path.is_absolute() {
        return Err(ArcticError::Security(format!(
            "file path must be absolute: '{}'",
            path.display()
        )));
    }
    reject_symlink(path)?;

    let meta = fs::metadata(path)?;
    if !meta.is_file() {
        return Err(ArcticError::Platform(format!(
            "expected regular file at '{}'",
            path.display()
        )));
    }
    if meta.len() > max_bytes {
        return Err(ArcticError::Security(format!(
            "file '{}' exceeds maximum allowed size ({} > {} bytes)",
            path.display(),
            meta.len(),
            max_bytes
        )));
    }

    let file = fs::File::open(path)?;
    let mut limited = file.take(max_bytes.saturating_add(1));
    let mut buffer = Vec::with_capacity(meta.len() as usize);
    limited.read_to_end(&mut buffer)?;

    if buffer.len() as u64 > max_bytes {
        return Err(ArcticError::Security(format!(
            "file '{}' grew beyond maximum allowed size ({max_bytes} bytes) while reading",
            path.display()
        )));
    }

    Ok(buffer)
}

/// Atomically writes `contents` to `target` using a sibling temp file, `sync_all`,
/// and `rename`. Refuses symbolic links at `target`.
pub fn atomic_write(target: &Path, contents: &[u8]) -> Result<()> {
    if !target.is_absolute() {
        return Err(ArcticError::Security(format!(
            "target path must be absolute: '{}'",
            target.display()
        )));
    }
    let parent = target.parent().ok_or_else(|| {
        ArcticError::Platform(format!("target path has no parent: '{}'", target.display()))
    })?;
    ensure_dir(parent)?;
    reject_symlink(target)?;

    let temp_path = unique_temp_path(parent, target);
    let write_result = (|| -> Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)?;
        file.write_all(contents)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp_path, target)?;
        Ok(())
    })();

    if write_result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }

    write_result
}

/// Copies `source` into `backup_dir` using atomic write and returns the backup path.
pub fn backup_file(source: &Path, backup_dir: &Path, max_bytes: u64) -> Result<PathBuf> {
    let contents = read_bounded(source, max_bytes)?;
    ensure_dir(backup_dir)?;

    let file_name = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| ArcticError::Platform("source file has invalid file name".to_string()))?;

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let backup_path = backup_dir.join(format!("{file_name}.{stamp}.{seq}.bak"));

    atomic_write(&backup_path, &contents)?;
    Ok(backup_path)
}

/// Restores a previously created backup file into `target` atomically.
pub fn restore_file(backup_path: &Path, target: &Path, max_bytes: u64) -> Result<()> {
    let contents = read_bounded(backup_path, max_bytes)?;
    atomic_write(target, &contents)
}

/// Removes a file if it exists, refusing to delete symbolic links.
pub fn remove_file_if_exists(path: &Path) -> Result<()> {
    if !path.is_absolute() {
        return Err(ArcticError::Security(format!(
            "file path must be absolute: '{}'",
            path.display()
        )));
    }
    reject_symlink(path)?;
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(ArcticError::Io(err)),
    }
}

fn unique_temp_path(parent: &Path, target: &Path) -> PathBuf {
    let stem = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("arctic");
    let pid = std::process::id();
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    parent.join(format!(".{stem}.{pid}.{seq}.tmp"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_relative_paths_in_ensure_dir() {
        assert!(ensure_dir(Path::new("relative/dir")).is_err());
    }

    #[test]
    fn rejects_escape_in_ensure_child_within() {
        let root = if cfg!(target_os = "windows") {
            Path::new(r"C:\Example\Root")
        } else {
            Path::new("/tmp/arctic-root-test")
        };
        let escaped = if cfg!(target_os = "windows") {
            Path::new(r"C:\Example\Other")
        } else {
            Path::new("/tmp/arctic-other-test")
        };
        assert!(ensure_child_within(root, escaped).is_err());
        assert!(ensure_child_within(root, root).is_err());
    }
}
