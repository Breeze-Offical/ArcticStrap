//! Pure cryptographic verification engine (decoupled from transport and install).

use std::fs::File;
use std::io::Read;
use std::path::Path;

use arctic_core::{ArcticError, Result};
use arctic_platform::safe_fs;
use ed25519_dalek::Signature;
use sha2::{Digest, Sha256};

use crate::keys::Keyring;
use crate::manifest::{
    ArtifactSpec, ManifestSignature, SignatureScheme, SignedManifest, UpdatePolicy,
    validate_https_url,
};
use crate::version::SemVer;

/// Output of a fully verified manifest and selected artifact matching policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedManifest {
    /// Verified manifest payload.
    pub manifest: SignedManifest,
    /// Selected artifact matching `policy.required_target`.
    pub artifact: ArtifactSpec,
    /// Decoded expected 32-byte SHA-256 digest.
    pub expected_sha256: [u8; 32],
    /// Key ID that successfully verified the manifest signature.
    pub verified_by_key_id: String,
}

/// Computes SHA-256 over an in-memory byte slice.
pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize().into()
}

/// Streams a reader and returns `(bytes_read, sha256_digest)`.
pub fn sha256_reader(reader: &mut impl Read) -> Result<(u64, [u8; 32])> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 16 * 1024];
    let mut total: u64 = 0;

    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total = total.saturating_add(n as u64);
    }

    Ok((total, hasher.finalize().into()))
}

/// Constant-time comparison for two 32-byte digests.
pub fn constant_time_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff: u8 = 0;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

/// Verifies a raw manifest's Ed25519 signature BEFORE parsing its JSON, then
/// enforces schema, target, prerelease, anti-downgrade, size, and HTTPS URL
/// policies.
pub fn verify_manifest(
    raw_manifest_bytes: &[u8],
    signature: &ManifestSignature,
    keyring: &Keyring,
    policy: &UpdatePolicy,
    current_version: &SemVer,
) -> Result<VerifiedManifest> {
    if signature.scheme != SignatureScheme::Ed25519 {
        return Err(ArcticError::Security(
            "unsupported manifest signature scheme".to_string(),
        ));
    }

    let sig_bytes: [u8; 64] = signature.signature.as_slice().try_into().map_err(|_| {
        ArcticError::Security(format!(
            "invalid Ed25519 signature length: expected 64 bytes, got {}",
            signature.signature.len()
        ))
    })?;

    let verifying_key = keyring.active_verifying_key(&signature.key_id)?;
    let ed_sig = Signature::from_bytes(&sig_bytes);

    verifying_key
        .verify_strict(raw_manifest_bytes, &ed_sig)
        .map_err(|err| {
            ArcticError::Security(format!(
                "manifest Ed25519 signature verification failed for key '{}': {err}",
                signature.key_id
            ))
        })?;

    // Only parse manifest JSON AFTER cryptographic verification succeeds.
    let manifest: SignedManifest = serde_json::from_slice(raw_manifest_bytes)
        .map_err(|err| ArcticError::Update(format!("failed to parse verified manifest: {err}")))?;

    if manifest.schema_version != 1 {
        return Err(ArcticError::Update(format!(
            "unsupported manifest schema_version {}",
            manifest.schema_version
        )));
    }

    if manifest.version.is_prerelease() && !policy.allow_prerelease {
        return Err(ArcticError::Update(format!(
            "manifest version {} is a prerelease and prereleases are disabled",
            manifest.version
        )));
    }

    if !policy.allow_downgrade && manifest.version < *current_version {
        return Err(ArcticError::Security(format!(
            "refusing downgrade from {current_version} to {}",
            manifest.version
        )));
    }

    if let Some(min_from) = &manifest.min_supported_from {
        if *current_version < *min_from {
            return Err(ArcticError::Update(format!(
                "current version {current_version} is below manifest minimum supported {min_from}"
            )));
        }
    }

    let artifact = manifest
        .artifacts
        .iter()
        .find(|a| a.target == policy.required_target)
        .cloned()
        .ok_or_else(|| {
            ArcticError::Update(format!(
                "verified manifest contains no artifact for target '{}'",
                policy.required_target
            ))
        })?;

    if artifact.size_bytes == 0 || artifact.size_bytes > policy.max_artifact_bytes {
        return Err(ArcticError::Security(format!(
            "artifact size {} is outside policy bounds (1..={})",
            artifact.size_bytes, policy.max_artifact_bytes
        )));
    }

    validate_https_url(&artifact.download_url, &policy.allowed_hosts)?;
    let expected_sha256 = artifact.decode_sha256()?;

    Ok(VerifiedManifest {
        manifest,
        artifact,
        expected_sha256,
        verified_by_key_id: signature.key_id.clone(),
    })
}

/// Verifies an in-memory artifact against a previously signature-verified manifest.
pub fn verify_artifact_bytes(verified: &VerifiedManifest, artifact_bytes: &[u8]) -> Result<()> {
    let actual_size = artifact_bytes.len() as u64;
    if actual_size != verified.artifact.size_bytes {
        return Err(ArcticError::Security(format!(
            "artifact size mismatch: expected {} bytes, got {actual_size}",
            verified.artifact.size_bytes
        )));
    }

    let actual_digest = sha256_bytes(artifact_bytes);
    if !constant_time_eq_32(&actual_digest, &verified.expected_sha256) {
        return Err(ArcticError::Security(
            "artifact SHA-256 digest does not match signed manifest".to_string(),
        ));
    }

    Ok(())
}

/// Verifies a staged file on disk (refusing symlinks) against a verified manifest.
pub fn verify_staged_file(verified: &VerifiedManifest, staged_path: &Path) -> Result<()> {
    safe_fs::reject_symlink(staged_path)?;
    let mut file = File::open(staged_path)?;
    let (actual_size, actual_digest) = sha256_reader(&mut file)?;

    if actual_size != verified.artifact.size_bytes {
        return Err(ArcticError::Security(format!(
            "staged artifact size mismatch: expected {} bytes, got {actual_size}",
            verified.artifact.size_bytes
        )));
    }

    if !constant_time_eq_32(&actual_digest, &verified.expected_sha256) {
        return Err(ArcticError::Security(
            "staged artifact SHA-256 digest does not match signed manifest".to_string(),
        ));
    }

    Ok(())
}
