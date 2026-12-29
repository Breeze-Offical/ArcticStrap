//! Non-Windows development stub backend.
//!
//! ArcticStrap is Windows-only for end users. This stub exists solely so that
//! development and backend testing run cleanly on Arch Linux without touching
//! Windows APIs.

use std::path::PathBuf;

use arctic_core::Result;

use crate::{InstallScope, OsInfo, Platform, RobloxInstallRoot};

/// Non-Windows development stub implementation.
#[derive(Debug, Clone, Copy, Default)]
pub struct CurrentPlatform;

impl Platform for CurrentPlatform {
    fn name(&self) -> &'static str {
        "linux-dev-stub"
    }

    fn is_supported_runtime(&self) -> bool {
        false
    }

    fn os_info(&self) -> OsInfo {
        OsInfo {
            os_name: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            is_wow64: None,
            windows_version: None,
            version_note: Some("running on non-Windows development stub".to_string()),
        }
    }

    fn data_dir(&self) -> Result<PathBuf> {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .map(|h| h.join(".local/share"))
            })
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        Ok(base.join("arcticstrap-dev"))
    }

    fn roblox_install_dir(&self) -> Result<PathBuf> {
        Ok(self.data_dir()?.join("roblox-versions-stub"))
    }

    fn roblox_install_roots(&self) -> Result<Vec<RobloxInstallRoot>> {
        Ok(vec![RobloxInstallRoot {
            scope: InstallScope::PerUser,
            versions_dir: self.roblox_install_dir()?,
            user_writable: true,
        }])
    }

    fn roblox_basic_settings_path(&self) -> Result<PathBuf> {
        Ok(self
            .data_dir()?
            .join("roblox-stub")
            .join("GlobalBasicSettings_13.xml"))
    }
}
