//! Strict Roblox Player version validation and installation discovery.

use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};

use arctic_core::{ArcticError, Result};
use arctic_platform::safe_fs;
use arctic_platform::{InstallScope, Platform, RobloxInstallRoot};
use serde::{Deserialize, Serialize};

const VERSION_PREFIX: &str = "version-";
/// Minimum hex hash length accepted after `version-` (Roblox currently uses 16).
const MIN_HASH_LEN: usize = 16;
/// Maximum hex hash length accepted after `version-` to bound input size.
const MAX_HASH_LEN: usize = 64;
/// Standard executable filename for the official Roblox Player on Windows.
pub const ROBLOX_PLAYER_EXE: &str = "RobloxPlayerBeta.exe";

/// A validated Roblox Player version identifier (e.g. `version-0123456789abcdef`).
///
/// The inner string is private so callers cannot construct unvalidated values.
/// Only strings matching `version-` followed by 16..=64 lowercase ASCII hex
/// characters are accepted.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RobloxVersion(String);

impl RobloxVersion {
    /// Parses and strictly validates a Roblox Player version identifier.
    ///
    /// Rejects empty strings, uppercase or non-hex characters, whitespace,
    /// control characters, path separators (`/` and `\`), traversal sequences
    /// (`..`), and overly short or overly long identifiers.
    pub fn parse(raw: &str) -> Result<Self> {
        let Some(hash) = raw.strip_prefix(VERSION_PREFIX) else {
            return Err(ArcticError::Security(format!(
                "invalid Roblox version {raw:?}: must start with '{VERSION_PREFIX}'"
            )));
        };

        if !(MIN_HASH_LEN..=MAX_HASH_LEN).contains(&hash.len()) {
            return Err(ArcticError::Security(format!(
                "invalid Roblox version {raw:?}: hash length must be {MIN_HASH_LEN}..={MAX_HASH_LEN}"
            )));
        }

        if !hash
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            return Err(ArcticError::Security(format!(
                "invalid Roblox version {raw:?}: hash must be lowercase ASCII hexadecimal"
            )));
        }

        Ok(Self(raw.to_owned()))
    }

    /// Returns the validated version string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Resolves this version's directory strictly as a direct child of `versions_root`.
    ///
    /// Performs both lexical checks and, when paths exist on disk, canonical
    /// containment + symlink refusal via [`safe_fs::ensure_child_within`].
    pub fn resolve_within(&self, versions_root: &Path) -> Result<PathBuf> {
        if !versions_root.is_absolute() {
            return Err(ArcticError::Security(
                "versions_root must be an absolute path".to_string(),
            ));
        }

        let candidate = versions_root.join(&self.0);

        if candidate.parent() != Some(versions_root) {
            return Err(ArcticError::Security(format!(
                "resolved Roblox path escapes versions_root for {}",
                self.0
            )));
        }

        match candidate.components().next_back() {
            Some(Component::Normal(name)) if name == self.0.as_str() => {}
            _ => {
                return Err(ArcticError::Security(format!(
                    "resolved Roblox path is not a normal child directory for {}",
                    self.0
                )));
            }
        }

        safe_fs::ensure_child_within(versions_root, &candidate)
    }
}

impl TryFrom<String> for RobloxVersion {
    type Error = ArcticError;

    fn try_from(value: String) -> Result<Self> {
        Self::parse(&value)
    }
}

impl From<RobloxVersion> for String {
    fn from(version: RobloxVersion) -> Self {
        version.0
    }
}

impl fmt::Display for RobloxVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Discovered Roblox Player version directory metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledVersion {
    /// Validated Roblox version identifier.
    pub version: RobloxVersion,
    /// Installation scope (`per_user` or `machine_wide`).
    pub scope: InstallScope,
    /// Whether this installation root is expected to be user-writable.
    pub user_writable: bool,
    /// Absolute directory path containing this version's files.
    pub install_dir: PathBuf,
    /// Path to `RobloxPlayerBeta.exe` if present and not a symlink.
    pub executable_path: Option<PathBuf>,
}

/// Result of inspecting all candidate Roblox installation roots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryReport {
    /// Roots that were inspected.
    pub roots_checked: Vec<RobloxInstallRoot>,
    /// Valid Roblox Player installations found across all roots.
    pub installations: Vec<InstalledVersion>,
    /// Non-fatal warnings (e.g. skipped malformed directories or symlinks).
    pub warnings: Vec<String>,
}

/// Discovers valid Roblox Player installations across all platform candidate roots.
pub fn discover_installations(platform: &dyn Platform) -> Result<DiscoveryReport> {
    let roots = platform.roblox_install_roots()?;
    let mut installations = Vec::new();
    let mut warnings = Vec::new();

    for root in &roots {
        if !root.versions_dir.exists() {
            continue;
        }

        if let Err(err) = safe_fs::reject_symlink(&root.versions_dir) {
            warnings.push(format!(
                "skipped symlink root '{}': {err}",
                root.versions_dir.display()
            ));
            continue;
        }

        let entries = match fs::read_dir(&root.versions_dir) {
            Ok(iter) => iter,
            Err(err) => {
                warnings.push(format!(
                    "failed to read root '{}': {err}",
                    root.versions_dir.display()
                ));
                continue;
            }
        };

        for entry_res in entries {
            let entry = match entry_res {
                Ok(e) => e,
                Err(err) => {
                    warnings.push(format!(
                        "failed to inspect entry in '{}': {err}",
                        root.versions_dir.display()
                    ));
                    continue;
                }
            };

            let file_name = entry.file_name();
            let Some(name_str) = file_name.to_str() else {
                warnings.push(format!(
                    "skipped non-UTF-8 entry in '{}'",
                    root.versions_dir.display()
                ));
                continue;
            };

            let version = match RobloxVersion::parse(name_str) {
                Ok(v) => v,
                Err(_) => {
                    // Ignore unrelated files/directories rather than failing discovery.
                    continue;
                }
            };

            let install_dir = match version.resolve_within(&root.versions_dir) {
                Ok(dir) => dir,
                Err(err) => {
                    warnings.push(format!("skipped unsafe directory '{name_str}': {err}"));
                    continue;
                }
            };

            if !matches!(fs::metadata(&install_dir), Ok(m) if m.is_dir()) {
                continue;
            }

            let exe_candidate = install_dir.join(ROBLOX_PLAYER_EXE);
            let executable_path = match safe_fs::ensure_child_within(&install_dir, &exe_candidate) {
                Ok(safe_exe) if safe_exe.is_file() => Some(safe_exe),
                _ => None,
            };

            installations.push(InstalledVersion {
                version,
                scope: root.scope,
                user_writable: root.user_writable,
                install_dir,
                executable_path,
            });
        }
    }

    installations.sort_by(|a, b| a.version.cmp(&b.version));

    Ok(DiscoveryReport {
        roots_checked: roots,
        installations,
        warnings,
    })
}

/// Convenience helper returning all valid discovered installations, or an error
/// if no valid Roblox Player installation is available.
pub fn installed_versions(platform: &dyn Platform) -> Result<Vec<InstalledVersion>> {
    let report = discover_installations(platform)?;
    if report.installations.is_empty() {
        return Err(ArcticError::Roblox(
            "no valid Roblox Player installations were found".to_string(),
        ));
    }
    Ok(report.installations)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_roblox_version() {
        let parsed = RobloxVersion::parse("version-0123456789abcdef").unwrap();
        assert_eq!(parsed.as_str(), "version-0123456789abcdef");
        assert_eq!(parsed.to_string(), "version-0123456789abcdef");
    }

    #[test]
    fn rejects_malformed_and_traversal_versions() {
        let invalid = [
            "",
            "version-",
            "version-1234",
            "version-0123456789ABCDEF",
            "../version-0123456789abcdef",
            "version-0123456789abcdef/../../evil",
            "version-0123456789abcdef\\..\\evil",
            "version-0123456789abcdef ",
            "version-0123456789abcdef\0",
            "0123456789abcdef",
        ];

        for candidate in invalid {
            assert!(
                RobloxVersion::parse(candidate).is_err(),
                "expected rejection for {candidate:?}"
            );
        }
    }

    #[test]
    fn rejects_relative_versions_root() {
        let version = RobloxVersion::parse("version-0123456789abcdef").unwrap();
        assert!(version.resolve_within(Path::new("relative/path")).is_err());
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn resolves_direct_child_on_unix() {
        let root = Path::new("/tmp/roblox-versions");
        let version = RobloxVersion::parse("version-0123456789abcdef").unwrap();
        assert_eq!(
            version.resolve_within(root).unwrap(),
            root.join("version-0123456789abcdef")
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn resolves_direct_child_on_windows() {
        let root = Path::new(r"C:\Users\Example\AppData\Local\Roblox\Versions");
        let version = RobloxVersion::parse("version-0123456789abcdef").unwrap();
        assert_eq!(
            version.resolve_within(root).unwrap(),
            root.join("version-0123456789abcdef")
        );
    }
}
