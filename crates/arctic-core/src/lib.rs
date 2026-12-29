//! Core shared types, persistent configuration, error definitions, structured
//! logging, and lightweight background task utilities for ArcticStrap.

pub mod config;
pub mod error;
pub mod logging;
pub mod runtime;

pub use config::{
    AppConfig, CONFIG_SCHEMA_VERSION, DiagnosticsSettings, LogSettings, ProfileSettings,
    RobloxSettings, UpdateSettings,
};
pub use error::{ArcticError, Result};
pub use logging::{
    LogConfig, LogFormat, LogLevel, LogSnapshot, Logger, MAX_LOG_VIEW_BYTES, init_default_logger,
    init_logger, read_log_tail,
};
pub use runtime::{CancellationToken, TaskHandle, spawn_cancellable};

/// Application name constant.
pub const APP_NAME: &str = "ArcticStrap";

/// Organization name constant.
pub const ORG_NAME: &str = "Breeze-offical";
