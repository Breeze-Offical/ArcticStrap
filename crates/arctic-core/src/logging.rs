//! Lightweight, GUI-safe structured logging with optional rotating file sink.
//!
//! Works both in CLI mode (`stderr` enabled) and in future Windows GUI subsystem
//! mode (`#![windows_subsystem = "windows"]`, where `stderr` is absent and logs
//! go strictly to a rotating file sink).
//!
//! Future upgrade path: `tracing` + `tracing-subscriber` can be slotted behind
//! this API in Stage 2+ if span-level instrumentation is needed.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Severity levels supported by the ArcticStrap logger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum LogLevel {
    /// Verbose diagnostic output.
    Debug = 0,
    /// General lifecycle information.
    Info = 1,
    /// Non-fatal anomalies or degraded fallbacks.
    Warn = 2,
    /// Fatal or operation-aborting failures.
    Error = 3,
}

impl LogLevel {
    /// Parses a log level string case-insensitively.
    pub fn from_env_str(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "debug" => Some(Self::Debug),
            "info" => Some(Self::Info),
            "warn" | "warning" => Some(Self::Warn),
            "error" => Some(Self::Error),
            _ => None,
        }
    }
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Debug => "DEBUG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        };
        f.write_str(label)
    }
}

/// Output format for emitted log records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogFormat {
    /// Human-readable single-line text format.
    #[default]
    Text,
    /// Structured JSON Lines (one JSON object per line).
    JsonLines,
}

/// Configuration for initializing the global logger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogConfig {
    /// Minimum severity emitted.
    pub level: LogLevel,
    /// Output format (`Text` or `JsonLines`).
    pub format: LogFormat,
    /// Whether to write to `stderr` (disable in GUI-only mode).
    pub stderr_enabled: bool,
    /// Optional absolute path for a rotating log file.
    pub file_path: Option<PathBuf>,
    /// Maximum size of the active log file in bytes before rotating to `.1`.
    pub max_file_bytes: u64,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            level: LogLevel::Info,
            format: LogFormat::Text,
            stderr_enabled: true,
            file_path: None,
            max_file_bytes: 2 * 1024 * 1024,
        }
    }
}

struct LoggerState {
    config: LogConfig,
    file_lock: Mutex<()>,
}

static LOGGER_STATE: OnceLock<Mutex<LoggerState>> = OnceLock::new();

/// Logger handle writing sanitized records to `stderr` and/or a rotating file.
#[derive(Debug, Clone, Copy, Default)]
pub struct Logger;

impl Logger {
    /// Emits a sanitized structured log line if `level` meets the active threshold.
    pub fn log(&self, level: LogLevel, target: &str, message: &str) {
        let Some(state_lock) = LOGGER_STATE.get() else {
            return;
        };
        let Ok(state) = state_lock.lock() else {
            return;
        };

        if level < state.config.level {
            return;
        }

        let safe_target = sanitize_log_text(target);
        let safe_message = sanitize_log_text(message);
        let line = format_record(state.config.format, level, &safe_target, &safe_message);

        if state.config.stderr_enabled {
            let mut stderr = io::stderr().lock();
            let _ = writeln!(stderr, "{line}");
            if level >= LogLevel::Warn {
                let _ = stderr.flush();
            }
        }

        if let Some(path) = &state.config.file_path {
            if let Ok(_guard) = state.file_lock.lock() {
                let _ = write_rotating_log(path, state.config.max_file_bytes, &line, level);
            }
        }
    }

    /// Returns the currently active minimum log level.
    pub fn min_level(&self) -> LogLevel {
        LOGGER_STATE
            .get()
            .and_then(|l| l.lock().ok())
            .map(|s| s.config.level)
            .unwrap_or(LogLevel::Info)
    }
}

/// Initializes or updates the global logger with explicit [`LogConfig`].
pub fn init_logger(config: LogConfig) -> Logger {
    if let Some(existing) = LOGGER_STATE.get() {
        if let Ok(mut state) = existing.lock() {
            state.config = config;
        }
        return Logger;
    }

    let _ = LOGGER_STATE.set(Mutex::new(LoggerState {
        config,
        file_lock: Mutex::new(()),
    }));
    Logger
}

/// Initializes the default logger using `ARCTIC_LOG` (defaults to `info`).
pub fn init_default_logger() -> Logger {
    let raw = std::env::var("ARCTIC_LOG").ok();
    let (level, invalid_value) = match raw {
        Some(value) => match LogLevel::from_env_str(&value) {
            Some(parsed) => (parsed, None),
            None => (LogLevel::Info, Some(value)),
        },
        None => (LogLevel::Info, None),
    };

    let logger = init_logger(LogConfig {
        level,
        ..LogConfig::default()
    });

    if let Some(value) = invalid_value {
        logger.log(
            LogLevel::Warn,
            "arctic-core::logging",
            &format!("Ignoring invalid ARCTIC_LOG value {value:?}; defaulting to INFO"),
        );
    }

    logger
}

/// Escapes ASCII control characters to prevent log-line injection.
fn sanitize_log_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_control() {
            for escaped in ch.escape_default() {
                out.push(escaped);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn format_record(format: LogFormat, level: LogLevel, target: &str, message: &str) -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    match format {
        LogFormat::Text => format!("[{ts}] [{level}] [{target}] {message}"),
        LogFormat::JsonLines => serde_json::json!({
            "ts": ts,
            "level": level.to_string(),
            "target": target,
            "message": message,
        })
        .to_string(),
    }
}

fn write_rotating_log(
    path: &Path,
    max_file_bytes: u64,
    line: &str,
    level: LogLevel,
) -> io::Result<()> {
    if !path.is_absolute() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "refusing to write log to symbolic link",
            ));
        }
        if max_file_bytes > 0 && meta.len().saturating_add(line.len() as u64) > max_file_bytes {
            let rotated = path.with_extension("log.1");
            let _ = fs::rename(path, rotated);
        }
    }

    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{line}")?;
    if level >= LogLevel::Warn {
        file.flush()?;
    }
    Ok(())
}

/// Default maximum bytes loaded when viewing logs in the UI (128 KiB).
pub const MAX_LOG_VIEW_BYTES: u64 = 128 * 1024;

/// Bounded snapshot read from a log file for safe UI display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogSnapshot {
    /// Absolute path that was read.
    pub path: PathBuf,
    /// Whether the snapshot was truncated to fit the byte limit.
    pub truncated: bool,
    /// Total file size on disk in bytes.
    pub total_bytes: u64,
    /// Sanitized lines (control characters escaped, never raw binary).
    pub lines: Vec<String>,
}

/// Reads the trailing portion of a log file safely (refusing symlinks and
/// capping memory to `max_bytes`).
pub fn read_log_tail(path: &Path, max_bytes: u64) -> io::Result<LogSnapshot> {
    if !path.is_absolute() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "log path must be absolute",
        ));
    }

    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "refusing to read log from symbolic link",
        ));
    }
    if !meta.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "log path is not a regular file",
        ));
    }

    let total_bytes = meta.len();
    let truncated = total_bytes > max_bytes;
    let start_offset = total_bytes.saturating_sub(max_bytes);

    use std::io::{Read, Seek, SeekFrom};
    let mut file = fs::File::open(path)?;
    if start_offset > 0 {
        file.seek(SeekFrom::Start(start_offset))?;
    }

    let mut buffer = Vec::with_capacity((total_bytes - start_offset) as usize);
    file.take(max_bytes).read_to_end(&mut buffer)?;

    let text = String::from_utf8_lossy(&buffer);
    let mut iter = text.lines();
    if truncated {
        // Drop a potentially partial first line when seeking mid-file.
        let _ = iter.next();
    }
    let lines = iter.map(sanitize_log_text).collect();

    Ok(LogSnapshot {
        path: path.to_path_buf(),
        truncated,
        total_bytes,
        lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_log_levels_case_insensitively() {
        assert_eq!(LogLevel::from_env_str("DEBUG"), Some(LogLevel::Debug));
        assert_eq!(LogLevel::from_env_str("info"), Some(LogLevel::Info));
        assert_eq!(LogLevel::from_env_str("Warning"), Some(LogLevel::Warn));
        assert_eq!(LogLevel::from_env_str("ERROR"), Some(LogLevel::Error));
        assert_eq!(LogLevel::from_env_str("invalid"), None);
    }

    #[test]
    fn formats_log_level_labels() {
        assert_eq!(LogLevel::Debug.to_string(), "DEBUG");
        assert_eq!(LogLevel::Info.to_string(), "INFO");
        assert_eq!(LogLevel::Warn.to_string(), "WARN");
        assert_eq!(LogLevel::Error.to_string(), "ERROR");
    }

    #[test]
    fn sanitizes_control_characters() {
        assert_eq!(
            sanitize_log_text("ok\n[ERROR] forged"),
            "ok\\n[ERROR] forged"
        );
    }
}
