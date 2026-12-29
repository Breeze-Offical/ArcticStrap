//! Safe reading, writing, backup, and restoration for official Roblox client
//! configuration (`GlobalBasicSettings_13.xml`).
//!
//! Security boundaries:
//! - Only accesses the user-owned, documented `GlobalBasicSettings_13.xml` path
//!   provided by [`Platform::roblox_basic_settings_path`].
//! - Never reads or writes authentication cookies, tokens, or protected binaries.
//! - Enforces size limits, symlink refusal, and atomic writes via [`safe_fs`].

use std::fs;
use std::path::{Path, PathBuf};

use arctic_core::{ArcticError, Result};
use arctic_platform::Platform;
use arctic_platform::safe_fs;
use serde::{Deserialize, Serialize};

/// Maximum allowed size of `GlobalBasicSettings_13.xml` (1 MiB) to guard against
/// unexpected or oversized files.
pub const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// Metadata describing a saved Roblox configuration backup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupRecord {
    /// Original configuration file path.
    pub source_path: PathBuf,
    /// Path where the backup snapshot was saved.
    pub backup_path: PathBuf,
}

/// Reads Roblox's official `GlobalBasicSettings_13.xml` as UTF-8 text.
///
/// Returns a clear [`ArcticError::Roblox`] error if the file does not exist or
/// is not valid UTF-8.
pub fn read_basic_settings(platform: &dyn Platform) -> Result<String> {
    let path = platform.roblox_basic_settings_path()?;
    if !path.exists() {
        return Err(ArcticError::Roblox(format!(
            "official Roblox configuration file not found at '{}'",
            path.display()
        )));
    }

    let bytes = safe_fs::read_bounded(&path, MAX_CONFIG_BYTES)?;
    String::from_utf8(bytes).map_err(|err| {
        ArcticError::Roblox(format!(
            "Roblox configuration file '{}' is not valid UTF-8: {err}",
            path.display()
        ))
    })
}

/// Safely creates a backup of `GlobalBasicSettings_13.xml` inside ArcticStrap's
/// dedicated backups directory before any modifications.
pub fn backup_basic_settings(platform: &dyn Platform) -> Result<BackupRecord> {
    let source_path = platform.roblox_basic_settings_path()?;
    if !source_path.exists() {
        return Err(ArcticError::Roblox(format!(
            "cannot back up missing Roblox configuration at '{}'",
            source_path.display()
        )));
    }

    let backup_dir = platform.backups_dir()?.join("roblox");
    let backup_path = safe_fs::backup_file(&source_path, &backup_dir, MAX_CONFIG_BYTES)?;

    Ok(BackupRecord {
        source_path,
        backup_path,
    })
}

/// Writes updated XML text to `GlobalBasicSettings_13.xml` atomically after
/// checking UTF-8/size limits and optionally taking a backup first.
pub fn write_basic_settings(
    platform: &dyn Platform,
    xml_contents: &str,
    create_backup: bool,
) -> Result<Option<BackupRecord>> {
    if xml_contents.is_empty() {
        return Err(ArcticError::Config(
            "refusing to write empty Roblox configuration".to_string(),
        ));
    }

    let bytes = xml_contents.as_bytes();
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        return Err(ArcticError::Security(format!(
            "Roblox configuration exceeds maximum size ({} > {MAX_CONFIG_BYTES} bytes)",
            bytes.len()
        )));
    }

    if !xml_contents.trim_start().starts_with('<') {
        return Err(ArcticError::Config(
            "Roblox configuration must begin with an XML element".to_string(),
        ));
    }

    let target = platform.roblox_basic_settings_path()?;
    let backup = if create_backup && target.exists() {
        Some(backup_basic_settings(platform)?)
    } else {
        None
    };

    safe_fs::atomic_write(&target, bytes)?;
    Ok(backup)
}

/// Lists available `.bak` configuration backup files inside `backups/roblox`,
/// sorted newest-first by filename. Skips symlinks and unrelated entries.
pub fn list_backups(platform: &dyn Platform) -> Result<Vec<PathBuf>> {
    let backups_root = platform.backups_dir()?.join("roblox");
    if !backups_root.exists() {
        return Ok(Vec::new());
    }
    safe_fs::reject_symlink(&backups_root)?;

    let mut backups = Vec::new();
    for entry in fs::read_dir(&backups_root)? {
        let entry = entry?;
        let candidate = entry.path();
        if candidate.extension().and_then(|e| e.to_str()) != Some("bak") {
            continue;
        }
        if safe_fs::ensure_child_within(&backups_root, &candidate).is_ok() && candidate.is_file() {
            backups.push(candidate);
        }
    }

    backups.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    Ok(backups)
}

/// Restores `GlobalBasicSettings_13.xml` from a backup file located strictly
/// inside ArcticStrap's `backups/roblox` directory.
pub fn restore_basic_settings(platform: &dyn Platform, backup_path: &Path) -> Result<()> {
    let backups_root = platform.backups_dir()?.join("roblox");
    let safe_backup = safe_fs::ensure_child_within(&backups_root, backup_path)?;

    if !safe_backup.is_file() {
        return Err(ArcticError::Roblox(format!(
            "backup file not found at '{}'",
            safe_backup.display()
        )));
    }

    let target = platform.roblox_basic_settings_path()?;
    safe_fs::restore_file(&safe_backup, &target, MAX_CONFIG_BYTES)
}
