//! Private artifact staging, transport abstraction, safe handoff plan, and
//! rollback support.
//!
//! No HTTP client is hardcoded here; transports implement [`ArtifactTransport`]
//! so cryptographic verification stays strictly independent from downloading.

use std::path::{Path, PathBuf};

use arctic_core::{ArcticError, Result};
use arctic_platform::Platform;
use arctic_platform::safe_fs;
use serde::{Deserialize, Serialize};

use crate::manifest::validate_https_url;
use crate::verify::{VerifiedManifest, verify_staged_file};

/// Transport boundary for downloading manifest artifacts into a private staging path.
pub trait ArtifactTransport {
    /// Downloads an HTTPS URL into `destination_path`, enforcing `max_bytes`.
    fn download_to_path(
        &self,
        url: &str,
        destination_path: &Path,
        max_bytes: u64,
    ) -> Result<()>;
}

/// Describes a verified artifact sitting inside ArcticStrap's private staging dir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedArtifact {
    /// Verified manifest that authorized this artifact.
    pub verified: VerifiedManifest,
    /// Absolute path to the verified file inside the private staging directory.
    pub staged_path: PathBuf,
}

/// Records a backup copy created prior to installing an update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollbackRecord {
    /// Original executable or target path that was backed up.
    pub target_path: PathBuf,
    /// Backup copy stored inside ArcticStrap's rollback directory.
    pub backup_path: PathBuf,
    /// Previous version string.
    pub previous_version: String,
}

/// Explicit handoff plan produced after verification succeeds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoffPlan {
    /// Verified staged artifact path (never executed before verification).
    pub staged_artifact_path: PathBuf,
    /// Target installation path to be replaced by a future handoff runner.
    pub target_path: PathBuf,
    /// Rollback snapshot created before any replacement begins.
    pub rollback: RollbackRecord,
}

/// Manages private staging directories and deletes unverified files on error.
pub struct StagingManager {
    staging_root: PathBuf,
}

impl StagingManager {
    /// Creates a staging manager scoped strictly to `platform.staging_dir()`.
    pub fn from_platform(platform: &dyn Platform) -> Result<Self> {
        let staging_root = platform.staging_dir()?;
        safe_fs::ensure_dir(&staging_root)?;
        Ok(Self { staging_root })
    }

    /// Returns the absolute staging root path.
    pub fn staging_root(&self) -> &Path {
        &self.staging_root
    }

    /// Downloads an artifact described by a *verified* manifest into private
    /// staging and verifies its size and SHA-256 digest before returning.
    ///
    /// On any transport or verification failure, the staged file is removed.
    pub fn fetch_and_verify(
        &self,
        verified: VerifiedManifest,
        transport: &dyn ArtifactTransport,
        allowed_hosts: &[String],
    ) -> Result<StagedArtifact> {
        validate_https_url(&verified.artifact.download_url, allowed_hosts)?;
        safe_fs::ensure_dir(&self.staging_root)?;

        let file_name = format!("arcticstrap-{}.staged", verified.manifest.version);
        let staged_path = self.staging_root.join(file_name);
        let staged_path = safe_fs::ensure_child_within(&self.staging_root, &staged_path)?;

        // Ensure no stale file or symlink occupies the staging target.
        safe_fs::remove_file_if_exists(&staged_path)?;

        let outcome = (|| -> Result<()> {
            transport.download_to_path(
                &verified.artifact.download_url,
                &staged_path,
                verified.artifact.size_bytes,
            )?;
            verify_staged_file(&verified, &staged_path)?;
            Ok(())
        })();

        if let Err(err) = outcome {
            let _ = safe_fs::remove_file_if_exists(&staged_path);
            return Err(err);
        }

        Ok(StagedArtifact {
            verified,
            staged_path,
        })
    }

    /// Removes a staged file cleanly if it exists inside the staging root.
    pub fn cleanup_staged(&self, staged_path: &Path) -> Result<()> {
        let safe_path = safe_fs::ensure_child_within(&self.staging_root, staged_path)?;
        safe_fs::remove_file_if_exists(&safe_path)
    }
}

/// Manages rollback snapshots for safe update handoffs.
pub struct RollbackManager {
    rollback_root: PathBuf,
}

impl RollbackManager {
    /// Creates a rollback manager scoped strictly to `platform.rollback_dir()`.
    pub fn from_platform(platform: &dyn Platform) -> Result<Self> {
        let rollback_root = platform.rollback_dir()?;
        safe_fs::ensure_dir(&rollback_root)?;
        Ok(Self { rollback_root })
    }

    /// Saves a rollback copy of `target_path` before preparing an installation handoff.
    pub fn prepare_rollback(
        &self,
        target_path: &Path,
        previous_version: &str,
        max_bytes: u64,
    ) -> Result<RollbackRecord> {
        if !target_path.is_file() {
            return Err(ArcticError::Update(format!(
                "cannot prepare rollback: target '{}' does not exist",
                target_path.display()
            )));
        }

        let backup_path = safe_fs::backup_file(target_path, &self.rollback_root, max_bytes)?;
        Ok(RollbackRecord {
            target_path: target_path.to_path_buf(),
            backup_path,
            previous_version: previous_version.to_string(),
        })
    }

    /// Prepares a verified [`HandoffPlan`] without executing or overwriting the
    /// running binary.
    pub fn build_handoff_plan(
        &self,
        staged: &StagedArtifact,
        target_path: &Path,
        previous_version: &str,
        max_bytes: u64,
    ) -> Result<HandoffPlan> {
        verify_staged_file(&staged.verified, &staged.staged_path)?;
        let rollback = self.prepare_rollback(target_path, previous_version, max_bytes)?;

        Ok(HandoffPlan {
            staged_artifact_path: staged.staged_path.clone(),
            target_path: target_path.to_path_buf(),
            rollback,
        })
    }

    /// Restores a previously recorded rollback snapshot atomically.
    pub fn rollback(&self, record: &RollbackRecord, max_bytes: u64) -> Result<()> {
        let safe_backup = safe_fs::ensure_child_within(&self.rollback_root, &record.backup_path)?;
        safe_fs::restore_file(&safe_backup, &record.target_path, max_bytes)
    }
}
