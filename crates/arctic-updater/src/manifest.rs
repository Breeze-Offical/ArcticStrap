//! Signed manifest schemas, update policy, and strict HTTPS URL validation.

use arctic_core::{ArcticError, Result};
use serde::{Deserialize, Serialize};

use crate::version::SemVer;

/// Supported signature schemes for signed release manifests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignatureScheme {
    /// Detached Ed25519 signature over the exact raw manifest bytes.
    Ed25519,
}

/// Detached cryptographic signature metadata accompanying a release manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestSignature {
    /// Signature algorithm used to produce `signature`.
    pub scheme: SignatureScheme,
    /// Identifier of the pinned release signing key (supports key rotation).
    pub key_id: String,
    /// Raw 64-byte Ed25519 signature bytes.
    pub signature: Vec<u8>,
}

/// Artifact entry inside a signed release manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtifactSpec {
    /// Target triple (e.g. `x86_64-pc-windows-msvc`).
    pub target: String,
    /// Approved HTTPS download URL.
    pub download_url: String,
    /// Lowercase hex-encoded SHA-256 digest of the artifact (64 characters).
    pub sha256_hex: String,
    /// Exact artifact length in bytes.
    pub size_bytes: u64,
}

impl ArtifactSpec {
    /// Decodes `sha256_hex` into a strict 32-byte digest array.
    pub fn decode_sha256(&self) -> Result<[u8; 32]> {
        decode_hex_32(&self.sha256_hex)
    }
}

/// Signed release manifest payload.
///
/// Always verify [`ManifestSignature`] over the exact raw manifest bytes
/// before deserializing this struct.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedManifest {
    /// Manifest format version (currently `1`).
    pub schema_version: u32,
    /// Release semantic version covered by the signature.
    pub version: SemVer,
    /// Minimum currently installed version allowed to upgrade directly (optional).
    pub min_supported_from: Option<SemVer>,
    /// Artifacts available in this release.
    pub artifacts: Vec<ArtifactSpec>,
}

/// Policy enforced against a signature-verified manifest before downloading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdatePolicy {
    /// Required target triple (e.g. `"x86_64-pc-windows-msvc"`).
    pub required_target: String,
    /// Allow installing prerelease versions.
    pub allow_prerelease: bool,
    /// Allow downgrading to a version older than the current running version.
    pub allow_downgrade: bool,
    /// Strict allowlist of approved download hostnames (lowercase).
    pub allowed_hosts: Vec<String>,
    /// Hard cap on artifact download size in bytes.
    pub max_artifact_bytes: u64,
}

impl UpdatePolicy {
    /// Strict default policy for Windows x86_64 release builds.
    pub fn windows_release_default(allowed_hosts: Vec<String>) -> Self {
        Self {
            required_target: "x86_64-pc-windows-msvc".to_string(),
            allow_prerelease: false,
            allow_downgrade: false,
            allowed_hosts,
            max_artifact_bytes: 256 * 1024 * 1024,
        }
    }
}

/// Validates that `url` uses HTTPS, has no embedded userinfo, and targets a
/// host in `allowed_hosts`.
pub fn validate_https_url(url: &str, allowed_hosts: &[String]) -> Result<String> {
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(ArcticError::Security(format!(
            "download URL {url:?} contains invalid whitespace or control characters"
        )));
    }

    let Some(rest) = url.strip_prefix("https://") else {
        return Err(ArcticError::Security(format!(
            "refusing non-HTTPS download URL: {url:?}"
        )));
    };

    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() {
        return Err(ArcticError::Security(format!(
            "download URL {url:?} is missing a host"
        )));
    }
    if authority.contains('@') {
        return Err(ArcticError::Security(format!(
            "download URL {url:?} must not contain embedded userinfo"
        )));
    }

    let host = match authority.split_once(':') {
        Some((h, port_str)) => {
            if port_str.is_empty() || !port_str.bytes().all(|b| b.is_ascii_digit()) {
                return Err(ArcticError::Security(format!(
                    "download URL {url:?} has an invalid port"
                )));
            }
            h
        }
        None => authority,
    }
    .to_ascii_lowercase();

    if host.is_empty() {
        return Err(ArcticError::Security(format!(
            "download URL {url:?} has an empty host"
        )));
    }

    let host_allowed = allowed_hosts
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(&host));
    if !host_allowed {
        return Err(ArcticError::Security(format!(
            "download URL host '{host}' is not in the approved allowlist"
        )));
    }

    Ok(host)
}

fn decode_hex_32(hex: &str) -> Result<[u8; 32]> {
    let bytes = hex.as_bytes();
    if bytes.len() != 64 {
        return Err(ArcticError::Security(format!(
            "expected 64-character SHA-256 hex digest, got {} characters",
            bytes.len()
        )));
    }

    let mut out = [0u8; 32];
    for (i, pair) in bytes.chunks_exact(2).enumerate() {
        let hi = hex_nibble(pair[0])?;
        let lo = hex_nibble(pair[1])?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

fn hex_nibble(byte: u8) -> Result<u8> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(ArcticError::Security(format!(
            "invalid hex character 0x{byte:02x} in SHA-256 digest"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_only_https_on_allowlisted_host() {
        let hosts = vec!["github.com".to_string()];
        assert!(
            validate_https_url(
                "https://github.com/Breeze-offical/ArcticStrap/releases",
                &hosts
            )
            .is_ok()
        );
        assert!(validate_https_url("http://github.com/file", &hosts).is_err());
        assert!(validate_https_url("https://evil.example/file", &hosts).is_err());
        assert!(validate_https_url("https://user@github.com/file", &hosts).is_err());
    }
}
