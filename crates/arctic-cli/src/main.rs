//! CLI entry point integrating ArcticStrap backend crates (Stages 1.0–1.5).

use std::path::PathBuf;

use anyhow::Result;
use arctic_core::config::MAX_APP_CONFIG_BYTES;
use arctic_core::{
    APP_NAME, AppConfig, LogConfig, LogLevel, ORG_NAME, init_default_logger, init_logger,
};
use arctic_net::{DiagnosticsConfig, run_diagnostics};
use arctic_platform::safe_fs;
use arctic_platform::{Platform, current_platform};
use arctic_roblox::{backup_basic_settings, discover_installations, restore_basic_settings};
use arctic_updater::offline_status;
use clap::{Parser, Subcommand};

const CONFIG_FILE_NAME: &str = "config.json";
const LOG_FILE_NAME: &str = "arcticstrap.log";

#[derive(Debug, Parser)]
#[command(name = "arctic-strap", version, about = "ArcticStrap bootstrapper CLI")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print platform, OS, and directory information.
    Info,
    /// Launch the Iced graphical interface.
    Gui,
    /// Manage official Roblox Player discovery and config backups.
    Roblox {
        #[command(subcommand)]
        action: RobloxCommand,
    },
    /// Run independent DNS and TCP handshake network diagnostics.
    Net {
        #[command(subcommand)]
        action: NetCommand,
    },
    /// Inspect, validate, or reset persistent ArcticStrap configuration.
    Config {
        #[command(subcommand)]
        action: ConfigCommand,
    },
    /// Display updater readiness and security status.
    Update {
        #[command(subcommand)]
        action: UpdateCommand,
    },
}

#[derive(Debug, Subcommand)]
enum RobloxCommand {
    /// Discover valid per-user and machine-wide Roblox Player installations.
    Discover,
    /// Back up Roblox's official GlobalBasicSettings_13.xml safely.
    BackupConfig,
    /// Restore GlobalBasicSettings_13.xml from a backup inside backups/roblox.
    RestoreConfig {
        /// Absolute path to a backup file inside ArcticStrap's backup directory.
        backup_path: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
enum NetCommand {
    /// Run DNS resolution and TCP handshake latency/jitter diagnostics.
    Diagnose {
        /// Target hostname or IP literal.
        #[arg(long)]
        host: Option<String>,
        /// TCP port (default from config, typically 443).
        #[arg(long)]
        port: Option<u16>,
        /// Number of sequential probe attempts (1..=20).
        #[arg(long)]
        samples: Option<u32>,
    },
}

#[derive(Debug, Subcommand)]
enum ConfigCommand {
    /// Print the active configuration as JSON.
    Show,
    /// Validate the configuration file on disk (or defaults if absent).
    Validate,
    /// Write default configuration atomically to disk.
    Reset,
}

#[derive(Debug, Subcommand)]
enum UpdateCommand {
    /// Show current updater status without performing unverified network fetches.
    Status,
}

fn load_or_default_config(platform: &dyn Platform) -> Result<AppConfig> {
    let path = platform.data_dir()?.join(CONFIG_FILE_NAME);
    if !path.exists() {
        return Ok(AppConfig::default());
    }
    let bytes = safe_fs::read_bounded(&path, MAX_APP_CONFIG_BYTES)?;
    let text = String::from_utf8(bytes)?;
    Ok(AppConfig::from_json_str(&text)?)
}

fn save_config(platform: &dyn Platform, config: &AppConfig) -> Result<PathBuf> {
    let path = platform.data_dir()?.join(CONFIG_FILE_NAME);
    let json = config.to_json_pretty()?;
    safe_fs::atomic_write(&path, json.as_bytes())?;
    Ok(path)
}

fn configure_logging(platform: &dyn Platform, config: &AppConfig) {
    let env_override = std::env::var("ARCTIC_LOG")
        .ok()
        .and_then(|v| LogLevel::from_env_str(&v));
    let level = env_override
        .or_else(|| LogLevel::from_env_str(&config.logging.level))
        .unwrap_or(LogLevel::Info);

    let file_path = if config.logging.file_enabled {
        platform.logs_dir().ok().map(|dir| dir.join(LOG_FILE_NAME))
    } else {
        None
    };

    let _ = init_logger(LogConfig {
        level,
        format: config.logging.format,
        stderr_enabled: true,
        file_path,
        max_file_bytes: config.logging.max_file_bytes,
    });
}

fn main() -> Result<()> {
    let logger = init_default_logger();
    let cli = Cli::parse();
    let platform = current_platform();

    if matches!(cli.command, Some(Command::Gui)) {
        logger.log(
            LogLevel::Info,
            "arctic-cli",
            &format!("Launching {APP_NAME} ({ORG_NAME}) Iced UI"),
        );
        arctic_ui::run()?;
        return Ok(());
    }

    let config = load_or_default_config(&platform)?;
    configure_logging(&platform, &config);

    logger.log(
        LogLevel::Info,
        "arctic-cli",
        &format!(
            "Starting {APP_NAME} ({ORG_NAME}) on backend '{}'",
            platform.name()
        ),
    );

    match cli.command.unwrap_or(Command::Info) {
        Command::Gui => unreachable!("handled above"),
        Command::Info => {
            let os = platform.os_info();
            println!("{APP_NAME} v{} ({ORG_NAME})", env!("CARGO_PKG_VERSION"));
            println!("Platform backend: {}", platform.name());
            println!("Supported runtime: {}", platform.is_supported_runtime());
            println!("OS / arch: {} / {}", os.os_name, os.arch);
            if let Some(note) = os.version_note {
                println!("OS version note: {note}");
            }
            println!("Data dir: {}", platform.data_dir()?.display());
            println!("Logs dir: {}", platform.logs_dir()?.display());
            println!("Staging dir: {}", platform.staging_dir()?.display());
            println!("Rollback dir: {}", platform.rollback_dir()?.display());
            for root in platform.roblox_install_roots()? {
                println!(
                    "Roblox root ({:?}, writable={}): {}",
                    root.scope,
                    root.user_writable,
                    root.versions_dir.display()
                );
            }
        }
        Command::Roblox { action } => match action {
            RobloxCommand::Discover => {
                let report = discover_installations(&platform)?;
                println!("{}", serde_json::to_string_pretty(&report)?);
            }
            RobloxCommand::BackupConfig => {
                let record = backup_basic_settings(&platform)?;
                println!("{}", serde_json::to_string_pretty(&record)?);
            }
            RobloxCommand::RestoreConfig { backup_path } => {
                restore_basic_settings(&platform, &backup_path)?;
                println!(
                    "Restored Roblox configuration from {}",
                    backup_path.display()
                );
            }
        },
        Command::Net { action } => match action {
            NetCommand::Diagnose {
                host,
                port,
                samples,
            } => {
                let diag_cfg = DiagnosticsConfig {
                    host: host.unwrap_or_else(|| config.diagnostics.default_host.clone()),
                    port: port.unwrap_or(config.diagnostics.default_port),
                    samples: samples.unwrap_or(config.diagnostics.default_samples),
                    timeout_ms: config.diagnostics.default_timeout_ms,
                    interval_ms: 100,
                };
                let report = run_diagnostics(&diag_cfg)?;
                println!("{}", serde_json::to_string_pretty(&report)?);
            }
        },
        Command::Config { action } => match action {
            ConfigCommand::Show => {
                println!("{}", config.to_json_pretty()?);
            }
            ConfigCommand::Validate => {
                config.validate()?;
                println!("Configuration is valid.");
            }
            ConfigCommand::Reset => {
                let defaults = AppConfig::default();
                let path = save_config(&platform, &defaults)?;
                println!("Wrote default configuration to {}", path.display());
            }
        },
        Command::Update { action } => match action {
            UpdateCommand::Status => {
                let status = offline_status(env!("CARGO_PKG_VERSION"));
                println!("{}", serde_json::to_string_pretty(&status)?);
            }
        },
    }

    Ok(())
}
