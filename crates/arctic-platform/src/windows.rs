//! Windows platform backend (Stage 1.0, `unsafe_code = "forbid"` compliant).
//!
//! All Windows-specific logic remains strictly isolated inside `arctic-platform`.
//!
//! # LocalAppData & OS Version Strategy
//!
//! Under the workspace's `unsafe_code = "forbid"` lint, this backend uses safe
//! environment lookups (`LOCALAPPDATA`, `ProgramFiles(x86)`, `PROCESSOR_ARCHITEW6432`)
//! with strict emptiness and absoluteness checks.
//!
//! Future upgrade path (requires an approved change to `unsafe_code = "deny"`
//! confined strictly to this file, or a vetted safe wrapper):
//! - `SHGetKnownFolderPath(FOLDERID_LocalAppData)` via `windows-sys`
//!   (`Win32_Foundation`, `Win32_System_Com`, `Win32_UI_Shell`) so profile
//!   resolution does not depend on mutable environment variables.
//! - `RtlGetVersion` or documented registry read of
//!   `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion` via `Win32_System_Registry`
//!   to populate `OsInfo::windows_version` accurately (including Windows 11 builds).
//!
//! # Roblox Installation Roots
//!
//! - **Per-user (primary)**: `%LOCALAPPDATA%\Roblox\Versions`
//! - **Machine-wide (secondary, read-only for standard users)**:
//!   `%ProgramFiles(x86)%\Roblox\Versions` (evaluated when present; ArcticStrap
//!   does not modify machine-wide installs or elevate privileges automatically).

use std::path::PathBuf;

use arctic_core::{ArcticError, Result};

use crate::{InstallScope, OsInfo, Platform, RobloxInstallRoot};

/// Windows platform implementation.
#[derive(Debug, Clone, Copy, Default)]
pub struct CurrentPlatform;

fn read_abs_env_dir(var_name: &str) -> Result<PathBuf> {
    let value = std::env::var_os(var_name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| {
            ArcticError::Platform(format!("{var_name} is not set, empty, or relative"))
        })?;
    Ok(value)
}

fn local_app_data() -> Result<PathBuf> {
    read_abs_env_dir("LOCALAPPDATA")
}

fn program_files_x86() -> Option<PathBuf> {
    read_abs_env_dir("ProgramFiles(x86)").ok()
}

fn detect_wow64() -> Option<bool> {
    let has_w6432 = std::env::var_os("PROCESSOR_ARCHITEW6432")
        .map(|v| !v.is_empty())
        .unwrap_or(false);
    Some(has_w6432)
}

impl Platform for CurrentPlatform {
    fn name(&self) -> &'static str {
        "windows"
    }

    fn is_supported_runtime(&self) -> bool {
        true
    }

    fn os_info(&self) -> OsInfo {
        OsInfo {
            os_name: "windows".to_string(),
            arch: std::env::consts::ARCH.to_string(),
            is_wow64: detect_wow64(),
            windows_version: None,
            version_note: Some(
                "exact Windows build version is unavailable under unsafe_code = \"forbid\"; \
                 migrate to RtlGetVersion or Win32_System_Registry once approved"
                    .to_string(),
            ),
        }
    }

    fn data_dir(&self) -> Result<PathBuf> {
        Ok(local_app_data()?.join("ArcticStrap"))
    }

    fn roblox_install_dir(&self) -> Result<PathBuf> {
        Ok(local_app_data()?.join("Roblox").join("Versions"))
    }

    fn roblox_install_roots(&self) -> Result<Vec<RobloxInstallRoot>> {
        let mut roots = vec![RobloxInstallRoot {
            scope: InstallScope::PerUser,
            versions_dir: self.roblox_install_dir()?,
            user_writable: true,
        }];

        if let Some(pf_x86) = program_files_x86() {
            roots.push(RobloxInstallRoot {
                scope: InstallScope::MachineWide,
                versions_dir: pf_x86.join("Roblox").join("Versions"),
                user_writable: false,
            });
        }

        Ok(roots)
    }

    fn roblox_basic_settings_path(&self) -> Result<PathBuf> {
        Ok(local_app_data()?
            .join("Roblox")
            .join("GlobalBasicSettings_13.xml"))
    }
}
