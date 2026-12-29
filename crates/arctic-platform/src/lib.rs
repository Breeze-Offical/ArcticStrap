//! Platform-isolated abstractions and safe filesystem operations for ArcticStrap.
//!
//! All OS-specific logic is confined to this crate. Windows implementations are
//! compiled under `#[cfg(target_os = "windows")]`, while non-Windows development
//! hosts use safe stubs so backend code can be developed on Arch Linux.
//!
//! # `unsafe_code` Policy
//!
//! The workspace keeps `unsafe_code = "forbid"`. Windows APIs that require
//! `unsafe` FFI (such as `SHGetKnownFolderPath` and `RtlGetVersion`) are
//! deliberately deferred until a justified lint change (`forbid` -> `deny`
//! scoped to `windows.rs`) or vetted safe wrapper is approved.

use std::path::PathBuf;

use arctic_core::Result;
use serde::{Deserialize, Serialize};

pub mod safe_fs;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::CurrentPlatform;

#[cfg(not(target_os = "windows"))]
mod linux_stub;
#[cfg(not(target_os = "windows"))]
pub use linux_stub::CurrentPlatform;

/// Installation scope for a Roblox Player directory candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallScope {
    /// Per-user installation (standard `%LOCALAPPDATA%\Roblox\Versions`).
    PerUser,
    /// Machine-wide installation (e.g. `%ProgramFiles(x86)%\Roblox\Versions`).
    MachineWide,
}

/// Candidate directory where Roblox Player versions may reside.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RobloxInstallRoot {
    /// Installation scope (`per_user` or `machine_wide`).
    pub scope: InstallScope,
    /// Absolute root path containing `version-<hex>` subdirectories.
    pub versions_dir: PathBuf,
    /// Whether this root is writable by the current standard user by default.
    pub user_writable: bool,
}

/// Parsed Windows version metadata when available.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowsVersion {
    /// Major OS version (e.g. `10` for Windows 10/11).
    pub major: u32,
    /// Minor OS version.
    pub minor: u32,
    /// OS build number (e.g. `22631` for Windows 11 23H2).
    pub build: u32,
    /// Optional human-readable display version (e.g. `"23H2"`).
    pub display_version: Option<String>,
}

/// Snapshot of host operating system and architecture details.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OsInfo {
    /// Operating system identifier (`"windows"` or `"linux-dev-stub"`).
    pub os_name: String,
    /// Compiled target CPU architecture (`std::env::consts::ARCH`).
    pub arch: String,
    /// Whether the process is running under WOW64 emulation on Windows.
    /// `None` when not applicable or unavailable.
    pub is_wow64: Option<bool>,
    /// Detailed Windows version if obtained from a trusted OS interface.
    /// `None` when running on a non-Windows host or when unavailable without FFI.
    pub windows_version: Option<WindowsVersion>,
    /// Human-readable note explaining any unavailable OS metadata.
    pub version_note: Option<String>,
}

/// Platform abstraction boundary used by higher-level ArcticStrap crates.
pub trait Platform {
    /// Human-readable platform backend name.
    fn name(&self) -> &'static str;

    /// Returns whether this backend represents a supported Windows runtime.
    fn is_supported_runtime(&self) -> bool;

    /// Returns operating system and architecture metadata for diagnostics.
    fn os_info(&self) -> OsInfo;

    /// Returns the base directory where ArcticStrap stores its data and profiles.
    fn data_dir(&self) -> Result<PathBuf>;

    /// Returns the directory where ArcticStrap stores persistent logs.
    fn logs_dir(&self) -> Result<PathBuf> {
        Ok(self.data_dir()?.join("logs"))
    }

    /// Returns the directory where Roblox config backups are stored.
    fn backups_dir(&self) -> Result<PathBuf> {
        Ok(self.data_dir()?.join("backups"))
    }

    /// Returns the private staging directory used for updater artifacts.
    fn staging_dir(&self) -> Result<PathBuf> {
        Ok(self.data_dir()?.join("staging"))
    }

    /// Returns the directory used to retain rollback binaries during updates.
    fn rollback_dir(&self) -> Result<PathBuf> {
        Ok(self.data_dir()?.join("rollback"))
    }

    /// Returns the primary per-user Roblox Player `Versions` directory.
    fn roblox_install_dir(&self) -> Result<PathBuf>;

    /// Returns all candidate Roblox Player installation roots (per-user first,
    /// followed by machine-wide roots when applicable on Windows).
    fn roblox_install_roots(&self) -> Result<Vec<RobloxInstallRoot>>;

    /// Returns the expected path to Roblox's official `GlobalBasicSettings_13.xml`
    /// configuration file, when discoverable.
    fn roblox_basic_settings_path(&self) -> Result<PathBuf>;
}

/// Returns the default platform implementation for the active compile target.
pub fn current_platform() -> CurrentPlatform {
    CurrentPlatform
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_platform_exposes_name_and_os_info() {
        let platform = current_platform();
        assert!(!platform.name().is_empty());
        let info = platform.os_info();
        assert!(!info.os_name.is_empty());
        assert!(!info.arch.is_empty());
    }

    #[test]
    fn derived_directories_are_children_of_data_dir() {
        let platform = current_platform();
        if let Ok(data) = platform.data_dir() {
            assert_eq!(platform.logs_dir().unwrap(), data.join("logs"));
            assert_eq!(platform.backups_dir().unwrap(), data.join("backups"));
            assert_eq!(platform.staging_dir().unwrap(), data.join("staging"));
            assert_eq!(platform.rollback_dir().unwrap(), data.join("rollback"));
        }
    }
}
