//! Cryptographically verified self-update architecture for ArcticStrap.
//!
//! Verification ([`verify`], [`keys`], [`manifest`], [`version`]) is strictly
//! decoupled from download transport and filesystem staging/rollback ([`staging`]).
//!
//! Core guarantees:
//! - Manifests are NEVER parsed or trusted before Ed25519 signature verification
//!   against an active pinned key succeeds (`verify_strict`).
//! - Revoked and unknown signing keys are always rejected.
//! - Anti-downgrade and prerelease policies are enforced via strict [`SemVer`].
//! - Only `https://` URLs targeting an explicitly allowlisted host are accepted.
//! - Staged artifacts are deleted immediately on size or SHA-256 mismatch and
//!   are never executed prior to verification.

pub mod keys;
pub mod manifest;
pub mod staging;
pub mod verify;
pub mod version;

pub use keys::{KeyStatus, Keyring, TrustedKey};
pub use manifest::{
    ArtifactSpec, ManifestSignature, SignatureScheme, SignedManifest, UpdatePolicy,
    validate_https_url,
};
pub use staging::{
    ArtifactTransport, HandoffPlan, RollbackManager, RollbackRecord, StagedArtifact,
    StagingManager,
};
pub use verify::{
    VerifiedManifest, constant_time_eq_32, sha256_bytes, sha256_reader, verify_artifact_bytes,
    verify_manifest, verify_staged_file,
};
pub use version::SemVer;

use serde::{Deserialize, Serialize};

/// High-level update availability summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateStatus {
    /// Currently running ArcticStrap version string.
    pub current_version: String,
    /// Latest verified available version string, if checked and verified.
    pub latest_version: Option<String>,
    /// Whether a verified update feed is currently configured.
    pub feed_configured: bool,
    /// Human-readable status note.
    pub note: String,
}

/// Returns the default Phase 1 updater status without performing unverified
/// network fetches.
pub fn offline_status(current_version: &str) -> UpdateStatus {
    UpdateStatus {
        current_version: current_version.to_string(),
        latest_version: None,
        feed_configured: false,
        note: "no verified HTTPS release feed and pinned public key are configured yet".to_string(),
    }
}
