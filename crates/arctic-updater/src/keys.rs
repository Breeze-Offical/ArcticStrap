//! Trusted Ed25519 public-key management with key rotation and revocation.

use std::collections::BTreeMap;

use arctic_core::{ArcticError, Result};
use ed25519_dalek::VerifyingKey;

/// Trust state of a pinned release signing key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyStatus {
    /// Key is valid for verifying release manifests.
    Active,
    /// Key has been revoked and must be rejected even if present in the keyring.
    Revoked,
}

/// A single pinned Ed25519 release signing public key.
#[derive(Debug, Clone)]
pub struct TrustedKey {
    /// Stable identifier referenced by `ManifestSignature::key_id`.
    pub key_id: String,
    /// Raw 32-byte Ed25519 public key.
    pub public_key_bytes: [u8; 32],
    /// Whether the key is active or revoked.
    pub status: KeyStatus,
}

impl TrustedKey {
    /// Creates an active trusted key entry.
    pub fn active(key_id: impl Into<String>, public_key_bytes: [u8; 32]) -> Self {
        Self {
            key_id: key_id.into(),
            public_key_bytes,
            status: KeyStatus::Active,
        }
    }

    /// Creates a revoked key entry (blocks signatures from a retired/compromised key).
    pub fn revoked(key_id: impl Into<String>, public_key_bytes: [u8; 32]) -> Self {
        Self {
            key_id: key_id.into(),
            public_key_bytes,
            status: KeyStatus::Revoked,
        }
    }

    /// Decodes the raw Ed25519 public key bytes into a [`VerifyingKey`].
    pub fn verifying_key(&self) -> Result<VerifyingKey> {
        VerifyingKey::from_bytes(&self.public_key_bytes).map_err(|err| {
            ArcticError::Security(format!(
                "invalid pinned Ed25519 public key '{}': {err}",
                self.key_id
            ))
        })
    }
}

/// Collection of pinned release signing keys supporting rotation and revocation.
#[derive(Debug, Clone, Default)]
pub struct Keyring {
    keys: BTreeMap<String, TrustedKey>,
}

impl Keyring {
    /// Creates an empty keyring.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or updates a key entry in the keyring.
    ///
    /// Returns an error if `key.key_id` is empty.
    pub fn add_key(&mut self, key: TrustedKey) -> Result<()> {
        if key.key_id.trim().is_empty() {
            return Err(ArcticError::Security(
                "trusted key_id must not be empty".to_string(),
            ));
        }
        self.keys.insert(key.key_id.clone(), key);
        Ok(())
    }

    /// Marks an existing key as revoked.
    pub fn revoke_key(&mut self, key_id: &str) -> Result<()> {
        let entry = self.keys.get_mut(key_id).ok_or_else(|| {
            ArcticError::Security(format!("cannot revoke unknown key_id '{key_id}'"))
        })?;
        entry.status = KeyStatus::Revoked;
        Ok(())
    }

    /// Resolves an active [`VerifyingKey`] for `key_id`, rejecting unknown or
    /// revoked keys.
    pub fn active_verifying_key(&self, key_id: &str) -> Result<VerifyingKey> {
        let entry = self.keys.get(key_id).ok_or_else(|| {
            ArcticError::Security(format!("untrusted or unknown signing key_id '{key_id}'"))
        })?;

        if entry.status != KeyStatus::Active {
            return Err(ArcticError::Security(format!(
                "signing key_id '{key_id}' has been revoked"
            )));
        }

        entry.verifying_key()
    }

    /// Returns the number of keys currently stored (active and revoked).
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Returns `true` if no keys are configured.
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}
