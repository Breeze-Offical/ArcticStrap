//! Persistent configuration schema, serialization, and validation.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{ArcticError, Result};
use crate::logging::{LogFormat, LogLevel};

/// Current configuration schema version.
pub const CONFIG_SCHEMA_VERSION: u32 = 1;

/// Maximum serialized configuration size accepted when loading from disk (256 KiB).
pub const MAX_APP_CONFIG_BYTES: u64 = 256 * 1024;

/// Top-level persistent ArcticStrap configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Configuration schema version for forward migration.
    pub schema_version: u32,
    /// Name of the active profile in `profiles`.
    pub active_profile: String,
    /// Named configuration profiles.
    pub profiles: BTreeMap<String, ProfileSettings>,
    /// Logging configuration.
    pub logging: LogSettings,
    /// Updater policy configuration.
    pub updates: UpdateSettings,
    /// Network diagnostic defaults.
    pub diagnostics: DiagnosticsSettings,
    /// Roblox companion settings.
    pub roblox: RobloxSettings,
}

/// Settings belonging to a single named user profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileSettings {
    /// Optional human-readable description.
    pub description: String,
    /// Whether to create a backup before editing official Roblox config files.
    pub auto_backup_roblox_config: bool,
}

/// Logging configuration persisted across sessions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogSettings {
    /// Minimum log level (`debug`, `info`, `warn`, `error`).
    pub level: String,
    /// Output format (`text` or `json_lines`).
    pub format: LogFormat,
    /// Enable writing logs to a rotating file inside `logs_dir`.
    pub file_enabled: bool,
    /// Maximum size of the active log file before rotation (bytes).
    pub max_file_bytes: u64,
}

/// Updater preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateSettings {
    /// Allow checking for updates automatically at startup (requires configured feed).
    pub check_on_startup: bool,
    /// Allow prerelease versions when verifying signed manifests.
    pub allow_prerelease: bool,
    /// Approved HTTPS release hostnames.
    pub allowed_hosts: Vec<String>,
}

/// Default parameters for independent network diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiagnosticsSettings {
    /// Default target hostname for diagnostics.
    pub default_host: String,
    /// Default TCP port.
    pub default_port: u16,
    /// Default number of sequential TCP handshake probes (`1..=20`).
    pub default_samples: u32,
    /// Default per-attempt timeout in milliseconds (`100..=10_000`).
    pub default_timeout_ms: u64,
}

/// Safe Roblox companion preferences (never bypasses official auth or security).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RobloxSettings {
    /// Prefer per-user Roblox installations over machine-wide installations.
    pub prefer_per_user: bool,
    /// Optional pinned/preferred validated version identifier string.
    pub preferred_version: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut profiles = BTreeMap::new();
        profiles.insert("default".to_string(), ProfileSettings::default());
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            active_profile: "default".to_string(),
            profiles,
            logging: LogSettings::default(),
            updates: UpdateSettings::default(),
            diagnostics: DiagnosticsSettings::default(),
            roblox: RobloxSettings::default(),
        }
    }
}

impl Default for ProfileSettings {
    fn default() -> Self {
        Self {
            description: "Default ArcticStrap profile".to_string(),
            auto_backup_roblox_config: true,
        }
    }
}

impl Default for LogSettings {
    fn default() -> Self {
        Self {
            level: "info".to_string(),
            format: LogFormat::Text,
            file_enabled: true,
            max_file_bytes: 2 * 1024 * 1024,
        }
    }
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self {
            check_on_startup: true,
            allow_prerelease: false,
            allowed_hosts: vec!["github.com".to_string()],
        }
    }
}

impl Default for DiagnosticsSettings {
    fn default() -> Self {
        Self {
            default_host: "www.roblox.com".to_string(),
            default_port: 443,
            default_samples: 4,
            default_timeout_ms: 2_000,
        }
    }
}

impl Default for RobloxSettings {
    fn default() -> Self {
        Self {
            prefer_per_user: true,
            preferred_version: None,
        }
    }
}

impl AppConfig {
    /// Parses and validates an `AppConfig` from JSON text.
    pub fn from_json_str(json: &str) -> Result<Self> {
        if json.len() as u64 > MAX_APP_CONFIG_BYTES {
            return Err(ArcticError::Config(format!(
                "configuration exceeds maximum allowed size ({MAX_APP_CONFIG_BYTES} bytes)"
            )));
        }

        let config: Self = serde_json::from_str(json)
            .map_err(|err| ArcticError::Config(format!("failed to parse config JSON: {err}")))?;
        config.validate()?;
        Ok(config)
    }

    /// Serializes this configuration as pretty-printed JSON after validating it.
    pub fn to_json_pretty(&self) -> Result<String> {
        self.validate()?;
        serde_json::to_string_pretty(self)
            .map_err(|err| ArcticError::Config(format!("failed to serialize config JSON: {err}")))
    }

    /// Validates all configuration invariants and bounds.
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != CONFIG_SCHEMA_VERSION {
            return Err(ArcticError::Config(format!(
                "unsupported config schema_version {} (expected {CONFIG_SCHEMA_VERSION})",
                self.schema_version
            )));
        }

        if self.active_profile.trim().is_empty() {
            return Err(ArcticError::Config(
                "active_profile must not be empty".to_string(),
            ));
        }

        if !self.profiles.contains_key(&self.active_profile) {
            return Err(ArcticError::Config(format!(
                "active_profile '{}' does not exist in profiles",
                self.active_profile
            )));
        }

        if LogLevel::from_env_str(&self.logging.level).is_none() {
            return Err(ArcticError::Config(format!(
                "invalid logging.level '{}'",
                self.logging.level
            )));
        }

        if self.logging.max_file_bytes < 4_096 {
            return Err(ArcticError::Config(
                "logging.max_file_bytes must be at least 4096 bytes".to_string(),
            ));
        }

        if self.diagnostics.default_host.trim().is_empty() {
            return Err(ArcticError::Config(
                "diagnostics.default_host must not be empty".to_string(),
            ));
        }

        if self.diagnostics.default_port == 0 {
            return Err(ArcticError::Config(
                "diagnostics.default_port must be greater than 0".to_string(),
            ));
        }

        if !(1..=20).contains(&self.diagnostics.default_samples) {
            return Err(ArcticError::Config(
                "diagnostics.default_samples must be in 1..=20".to_string(),
            ));
        }

        if !(100..=10_000).contains(&self.diagnostics.default_timeout_ms) {
            return Err(ArcticError::Config(
                "diagnostics.default_timeout_ms must be in 100..=10000".to_string(),
            ));
        }

        if self.updates.allowed_hosts.iter().any(|h| {
            h.trim().is_empty()
                || h.contains("://")
                || h.contains('/')
                || h.chars().any(|c| c.is_whitespace() || c.is_control())
        }) {
            return Err(ArcticError::Config(
                "updates.allowed_hosts entries must be bare non-empty hostnames".to_string(),
            ));
        }

        Ok(())
    }

    /// Creates a new named profile with default settings.
    pub fn create_profile(&mut self, raw_name: &str, description: &str) -> Result<String> {
        let name = validate_profile_name(raw_name)?;
        if self.profiles.contains_key(&name) {
            return Err(ArcticError::Config(format!(
                "profile '{name}' already exists"
            )));
        }
        self.profiles.insert(
            name.clone(),
            ProfileSettings {
                description: description.trim().to_string(),
                ..ProfileSettings::default()
            },
        );
        Ok(name)
    }

    /// Renames an existing profile, keeping `active_profile` consistent.
    pub fn rename_profile(&mut self, old_name: &str, raw_new_name: &str) -> Result<String> {
        let new_name = validate_profile_name(raw_new_name)?;
        if old_name == new_name {
            return Ok(new_name);
        }
        if self.profiles.contains_key(&new_name) {
            return Err(ArcticError::Config(format!(
                "profile '{new_name}' already exists"
            )));
        }
        let settings = self
            .profiles
            .remove(old_name)
            .ok_or_else(|| ArcticError::Config(format!("profile '{old_name}' does not exist")))?;
        self.profiles.insert(new_name.clone(), settings);
        if self.active_profile == old_name {
            self.active_profile = new_name.clone();
        }
        Ok(new_name)
    }

    /// Selects an existing profile as the active profile.
    pub fn select_profile(&mut self, name: &str) -> Result<()> {
        if !self.profiles.contains_key(name) {
            return Err(ArcticError::Config(format!(
                "profile '{name}' does not exist"
            )));
        }
        self.active_profile = name.to_string();
        Ok(())
    }

    /// Deletes a named profile, refusing to remove the last remaining profile.
    ///
    /// If the active profile is deleted, selects the first remaining profile.
    pub fn delete_profile(&mut self, name: &str) -> Result<()> {
        if self.profiles.len() <= 1 {
            return Err(ArcticError::Config(
                "cannot delete the last remaining profile".to_string(),
            ));
        }
        if self.profiles.remove(name).is_none() {
            return Err(ArcticError::Config(format!(
                "profile '{name}' does not exist"
            )));
        }
        if self.active_profile == name {
            if let Some(next_active) = self.profiles.keys().next().cloned() {
                self.active_profile = next_active;
            }
        }
        Ok(())
    }
}

fn validate_profile_name(raw: &str) -> Result<String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(ArcticError::Config(
            "profile name must not be empty".to_string(),
        ));
    }
    if name.len() > 64 {
        return Err(ArcticError::Config(
            "profile name must be at most 64 characters".to_string(),
        ));
    }
    if name
        .chars()
        .any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
    {
        return Err(ArcticError::Config(format!(
            "profile name {name:?} contains invalid characters"
        )));
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        let cfg = AppConfig::default();
        assert!(cfg.validate().is_ok());
        assert!(cfg.profiles.contains_key("default"));
    }

    #[test]
    fn profile_crud_lifecycle_keeps_active_valid() {
        let mut cfg = AppConfig::default();
        let created = cfg.create_profile("  gaming  ", "Low overhead").unwrap();
        assert_eq!(created, "gaming");
        assert!(cfg.create_profile("gaming", "").is_err());

        cfg.select_profile("gaming").unwrap();
        assert_eq!(cfg.active_profile, "gaming");

        let renamed = cfg.rename_profile("gaming", "main").unwrap();
        assert_eq!(renamed, "main");
        assert_eq!(cfg.active_profile, "main");

        cfg.delete_profile("main").unwrap();
        assert_eq!(cfg.active_profile, "default");
        assert!(cfg.delete_profile("default").is_err());
    }

    #[test]
    fn rejects_invalid_profile_names() {
        let mut cfg = AppConfig::default();
        assert!(cfg.create_profile("", "").is_err());
        assert!(cfg.create_profile("../evil", "").is_err());
        assert!(cfg.create_profile("bad\\name", "").is_err());
        assert!(cfg.create_profile("bad\nname", "").is_err());
    }
}
