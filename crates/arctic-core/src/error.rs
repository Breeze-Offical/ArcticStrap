//! Shared error types for ArcticStrap workspace crates.

use thiserror::Error;

/// Convenience result alias using [`ArcticError`].
pub type Result<T> = std::result::Result<T, ArcticError>;

/// Top-level error type shared across ArcticStrap crates.
#[derive(Debug, Error)]
pub enum ArcticError {
    /// An operation is not implemented for the current stage or platform.
    #[error("not implemented: {0}")]
    NotImplemented(&'static str),

    /// A platform-specific abstraction or filesystem safety check failed.
    #[error("platform error: {0}")]
    Platform(String),

    /// An invalid configuration value or schema was encountered.
    #[error("configuration error: {0}")]
    Config(String),

    /// A Roblox installation discovery or configuration error occurred.
    #[error("Roblox integration error: {0}")]
    Roblox(String),

    /// A network diagnostic error occurred.
    #[error("network error: {0}")]
    Network(String),

    /// An updater manifest, download, staging, or policy error occurred.
    #[error("update error: {0}")]
    Update(String),

    /// A security validation check failed (signature, digest, path containment, or URL policy).
    #[error("security validation failed: {0}")]
    Security(String),

    /// An I/O operation failed.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
