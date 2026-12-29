//! Roblox Player installation discovery, version validation, and official
//! client configuration management.
//!
//! Security boundaries:
//! - Never replaces, modifies, or injects into the official Roblox Player binary.
//! - Preserves official Roblox authentication, anti-cheat, and networking.
//! - Strictly validates version identifiers and confines all filesystem operations
//!   inside the intended installation or backup directories.

pub mod config;
pub mod version;

pub use config::{
    BackupRecord, MAX_CONFIG_BYTES, backup_basic_settings, list_backups, read_basic_settings,
    restore_basic_settings, write_basic_settings,
};
pub use version::{
    DiscoveryReport, InstalledVersion, RobloxVersion, discover_installations,
    installed_versions,
};
