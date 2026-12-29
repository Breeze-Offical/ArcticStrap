//! Settings page (Stage 2.4.1).
//!
//! Edits, validates, and persists supported `AppConfig` fields atomically.
//! Requires explicit confirmation before resetting configuration to defaults.

use arctic_core::{AppConfig, LogFormat};
use iced::widget::{checkbox, column, container, pick_list, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::components::{
    StatusTone, action_button, danger_button, disabled_button, feedback_banner, info_row,
    primary_button, section_header, status_card,
};
use crate::theme;

const LOG_LEVELS: [&str; 4] = ["debug", "info", "warn", "error"];
const LOG_FORMATS: [&str; 2] = ["text", "json_lines"];

/// Messages scoped to the Settings page.
#[derive(Debug, Clone)]
pub enum SettingsMsg {
    /// Selected logging level changed.
    LogLevelSelected(String),
    /// Selected logging format changed.
    LogFormatSelected(String),
    /// Toggle persistent rotating file logging.
    FileLoggingToggled(bool),
    /// Edit max log file size (bytes).
    MaxLogBytesChanged(String),
    /// Edit default diagnostic host.
    DiagHostChanged(String),
    /// Edit default diagnostic port.
    DiagPortChanged(String),
    /// Edit default diagnostic sample count.
    DiagSamplesChanged(String),
    /// Edit default diagnostic timeout (ms).
    DiagTimeoutChanged(String),
    /// Toggle update check on startup preference.
    CheckOnStartupToggled(bool),
    /// Toggle prerelease update policy preference.
    AllowPrereleaseToggled(bool),
    /// Edit comma-separated allowed HTTPS update hosts.
    AllowedHostsChanged(String),
    /// Toggle preferring per-user Roblox installations.
    PreferPerUserToggled(bool),
    /// Validate and save settings atomically.
    Save,
    /// Request confirmation before resetting settings to defaults.
    RequestReset,
    /// Cancel pending reset confirmation.
    CancelReset,
    /// Confirm resetting settings to defaults.
    ConfirmReset,
}

/// Editable draft state mirroring [`AppConfig`].
#[derive(Debug, Clone)]
pub struct SettingsPageState {
    /// Selected log level string.
    pub log_level: String,
    /// Selected log format label (`"text"` or `"json_lines"`).
    pub log_format: String,
    /// File logging toggle.
    pub file_enabled: bool,
    /// Editable max log file bytes.
    pub max_file_bytes: String,
    /// Editable default diagnostic host.
    pub diag_host: String,
    /// Editable default diagnostic port.
    pub diag_port: String,
    /// Editable default diagnostic samples.
    pub diag_samples: String,
    /// Editable default diagnostic timeout (ms).
    pub diag_timeout_ms: String,
    /// Update startup check toggle.
    pub check_on_startup: bool,
    /// Prerelease toggle.
    pub allow_prerelease: bool,
    /// Comma-separated allowed HTTPS update hosts.
    pub allowed_hosts: String,
    /// Prefer per-user Roblox installation root.
    pub prefer_per_user: bool,
    /// Whether an async save is in flight.
    pub saving: bool,
    /// Whether reset confirmation banner is visible.
    pub confirm_reset: bool,
    /// Non-fatal startup load warning (e.g. corrupt config file left untouched).
    pub load_warning: Option<String>,
    /// Inline status feedback banner.
    pub feedback: Option<(String, StatusTone)>,
}

impl SettingsPageState {
    /// Populates editable draft fields from an [`AppConfig`].
    pub fn from_config(config: &AppConfig, load_warning: Option<String>) -> Self {
        let log_format = match config.logging.format {
            LogFormat::Text => "text",
            LogFormat::JsonLines => "json_lines",
        }
        .to_string();

        Self {
            log_level: config.logging.level.clone(),
            log_format,
            file_enabled: config.logging.file_enabled,
            max_file_bytes: config.logging.max_file_bytes.to_string(),
            diag_host: config.diagnostics.default_host.clone(),
            diag_port: config.diagnostics.default_port.to_string(),
            diag_samples: config.diagnostics.default_samples.to_string(),
            diag_timeout_ms: config.diagnostics.default_timeout_ms.to_string(),
            check_on_startup: config.updates.check_on_startup,
            allow_prerelease: config.updates.allow_prerelease,
            allowed_hosts: config.updates.allowed_hosts.join(", "),
            prefer_per_user: config.roblox.prefer_per_user,
            saving: false,
            confirm_reset: false,
            load_warning,
            feedback: None,
        }
    }

    /// Validates draft fields and applies them onto a clone of `base`.
    pub fn build_validated_config(&self, base: &AppConfig) -> Result<AppConfig, String> {
        let mut next = base.clone();

        next.logging.level = self.log_level.clone();
        next.logging.format = match self.log_format.as_str() {
            "text" => LogFormat::Text,
            "json_lines" => LogFormat::JsonLines,
            other => return Err(format!("Unsupported log format '{other}'.")),
        };
        next.logging.file_enabled = self.file_enabled;
        next.logging.max_file_bytes = self
            .max_file_bytes
            .trim()
            .parse::<u64>()
            .map_err(|_| "Max log file size must be a positive integer (bytes).".to_string())?;

        next.diagnostics.default_host = self.diag_host.trim().to_string();
        next.diagnostics.default_port = self
            .diag_port
            .trim()
            .parse::<u16>()
            .map_err(|_| "Default port must be an integer (1..=65535).".to_string())?;
        next.diagnostics.default_samples = self
            .diag_samples
            .trim()
            .parse::<u32>()
            .map_err(|_| "Default samples must be an integer (1..=20).".to_string())?;
        next.diagnostics.default_timeout_ms = self
            .diag_timeout_ms
            .trim()
            .parse::<u64>()
            .map_err(|_| "Default timeout must be an integer (100..=10000 ms).".to_string())?;

        next.updates.check_on_startup = self.check_on_startup;
        next.updates.allow_prerelease = self.allow_prerelease;
        next.updates.allowed_hosts = self
            .allowed_hosts
            .split(',')
            .map(|h| h.trim().to_string())
            .filter(|h| !h.is_empty())
            .collect();

        next.roblox.prefer_per_user = self.prefer_per_user;

        next.validate().map_err(|e| e.to_string())?;
        Ok(next)
    }

    /// Updates fields from a [`SettingsMsg`] that only modifies draft state.
    pub fn apply_input(&mut self, msg: &SettingsMsg) {
        match msg {
            SettingsMsg::LogLevelSelected(v) => self.log_level = v.clone(),
            SettingsMsg::LogFormatSelected(v) => self.log_format = v.clone(),
            SettingsMsg::FileLoggingToggled(v) => self.file_enabled = *v,
            SettingsMsg::MaxLogBytesChanged(v) => self.max_file_bytes = v.clone(),
            SettingsMsg::DiagHostChanged(v) => self.diag_host = v.clone(),
            SettingsMsg::DiagPortChanged(v) => self.diag_port = v.clone(),
            SettingsMsg::DiagSamplesChanged(v) => self.diag_samples = v.clone(),
            SettingsMsg::DiagTimeoutChanged(v) => self.diag_timeout_ms = v.clone(),
            SettingsMsg::CheckOnStartupToggled(v) => self.check_on_startup = *v,
            SettingsMsg::AllowPrereleaseToggled(v) => self.allow_prerelease = *v,
            SettingsMsg::AllowedHostsChanged(v) => self.allowed_hosts = v.clone(),
            SettingsMsg::PreferPerUserToggled(v) => self.prefer_per_user = *v,
            SettingsMsg::RequestReset => self.confirm_reset = true,
            SettingsMsg::CancelReset => self.confirm_reset = false,
            SettingsMsg::Save | SettingsMsg::ConfirmReset => {}
        }
    }

    /// Applies the outcome of an async configuration save.
    pub fn apply_save_result(&mut self, result: Result<String, String>) {
        self.saving = false;
        self.confirm_reset = false;
        match result {
            Ok(path) => {
                self.load_warning = None;
                self.feedback = Some((
                    format!("Saved configuration to {path}."),
                    StatusTone::Success,
                ));
            }
            Err(err) => {
                self.feedback = Some((err, StatusTone::Error));
            }
        }
    }

    /// Renders the Stage 2.4.1 Settings page.
    pub fn view<'a, M: Clone + 'a>(
        &'a self,
        wrap: impl Fn(SettingsMsg) -> M + Copy + 'a,
    ) -> Element<'a, M> {
        let mut root = column![section_header(
            "Settings",
            "Validated ArcticStrap preferences persisted atomically to config.json.",
        )]
        .spacing(16)
        .width(Length::Fill);

        if let Some(warning) = &self.load_warning {
            root = root.push(feedback_banner(warning, StatusTone::Warning));
        }

        if let Some((msg, tone)) = &self.feedback {
            root = root.push(feedback_banner(msg, *tone));
        }

        let level_options: Vec<String> = LOG_LEVELS.iter().map(|s| (*s).to_string()).collect();
        let format_options: Vec<String> = LOG_FORMATS.iter().map(|s| (*s).to_string()).collect();

        let logging_body = column![
            row![
                text("Log Level")
                    .size(13)
                    .color(theme::TEXT_MUTED)
                    .width(Length::FillPortion(2)),
                pick_list(level_options, Some(self.log_level.clone()), move |v| {
                    wrap(SettingsMsg::LogLevelSelected(v))
                })
                .width(Length::FillPortion(3)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text("Log Format")
                    .size(13)
                    .color(theme::TEXT_MUTED)
                    .width(Length::FillPortion(2)),
                pick_list(format_options, Some(self.log_format.clone()), move |v| {
                    wrap(SettingsMsg::LogFormatSelected(v))
                })
                .width(Length::FillPortion(3)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            checkbox("Enable rotating file logging", self.file_enabled)
                .on_toggle(move |v| wrap(SettingsMsg::FileLoggingToggled(v)))
                .size(16)
                .text_size(13),
            row![
                text("Max Log File Bytes")
                    .size(13)
                    .color(theme::TEXT_MUTED)
                    .width(Length::FillPortion(2)),
                text_input("2097152", &self.max_file_bytes)
                    .on_input(move |v| wrap(SettingsMsg::MaxLogBytesChanged(v)))
                    .padding(8)
                    .size(13)
                    .style(theme::input_style)
                    .width(Length::FillPortion(3)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(10)
        .width(Length::Fill);

        let diag_body = column![
            row![
                text("Default Host")
                    .size(13)
                    .color(theme::TEXT_MUTED)
                    .width(Length::FillPortion(2)),
                text_input("www.roblox.com", &self.diag_host)
                    .on_input(move |v| wrap(SettingsMsg::DiagHostChanged(v)))
                    .padding(8)
                    .size(13)
                    .style(theme::input_style)
                    .width(Length::FillPortion(3)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text("Default Port")
                    .size(13)
                    .color(theme::TEXT_MUTED)
                    .width(Length::FillPortion(2)),
                text_input("443", &self.diag_port)
                    .on_input(move |v| wrap(SettingsMsg::DiagPortChanged(v)))
                    .padding(8)
                    .size(13)
                    .style(theme::input_style)
                    .width(Length::FillPortion(3)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text("Default Samples (1..=20)")
                    .size(13)
                    .color(theme::TEXT_MUTED)
                    .width(Length::FillPortion(2)),
                text_input("4", &self.diag_samples)
                    .on_input(move |v| wrap(SettingsMsg::DiagSamplesChanged(v)))
                    .padding(8)
                    .size(13)
                    .style(theme::input_style)
                    .width(Length::FillPortion(3)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text("Default Timeout ms (100..=10000)")
                    .size(13)
                    .color(theme::TEXT_MUTED)
                    .width(Length::FillPortion(2)),
                text_input("2000", &self.diag_timeout_ms)
                    .on_input(move |v| wrap(SettingsMsg::DiagTimeoutChanged(v)))
                    .padding(8)
                    .size(13)
                    .style(theme::input_style)
                    .width(Length::FillPortion(3)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(10)
        .width(Length::Fill);

        let updates_roblox_body = column![
            checkbox("Prefer per-user Roblox installations", self.prefer_per_user)
                .on_toggle(move |v| wrap(SettingsMsg::PreferPerUserToggled(v)))
                .size(16)
                .text_size(13),
            checkbox(
                "Check for updates on startup (requires verified feed)",
                self.check_on_startup,
            )
            .on_toggle(move |v| wrap(SettingsMsg::CheckOnStartupToggled(v)))
            .size(16)
            .text_size(13),
            checkbox(
                "Allow prerelease versions when verifying manifests",
                self.allow_prerelease,
            )
            .on_toggle(move |v| wrap(SettingsMsg::AllowPrereleaseToggled(v)))
            .size(16)
            .text_size(13),
            row![
                text("Allowed Update Hosts")
                    .size(13)
                    .color(theme::TEXT_MUTED)
                    .width(Length::FillPortion(2)),
                text_input("github.com", &self.allowed_hosts)
                    .on_input(move |v| wrap(SettingsMsg::AllowedHostsChanged(v)))
                    .padding(8)
                    .size(13)
                    .style(theme::input_style)
                    .width(Length::FillPortion(3)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            info_row(
                "Profile Storage",
                "Managed on the Roblox page".to_string(),
                theme::TEXT_MUTED,
            ),
        ]
        .spacing(10)
        .width(Length::Fill);

        let action_bar = if self.saving {
            row![
                disabled_button("Saving..."),
                disabled_button("Reset to Defaults...")
            ]
            .spacing(10)
        } else {
            row![
                primary_button("Save Settings", wrap(SettingsMsg::Save)),
                action_button("Reset to Defaults...", wrap(SettingsMsg::RequestReset)),
            ]
            .spacing(10)
        };

        root = root
            .push(status_card(
                "Logging",
                "Validated",
                StatusTone::Info,
                logging_body.into(),
            ))
            .push(status_card(
                "Network Diagnostic Defaults",
                "Validated",
                StatusTone::Info,
                diag_body.into(),
            ))
            .push(status_card(
                "Roblox & Update Policy",
                "Validated",
                StatusTone::Info,
                updates_roblox_body.into(),
            ))
            .push(action_bar);

        if self.confirm_reset {
            let confirm = container(
                column![
                    text("Confirm resetting all settings and profiles to defaults?")
                        .size(13)
                        .color(theme::STATUS_WARN),
                    row![
                        danger_button("Confirm Reset", wrap(SettingsMsg::ConfirmReset)),
                        action_button("Cancel", wrap(SettingsMsg::CancelReset)),
                    ]
                    .spacing(8),
                ]
                .spacing(8),
            )
            .width(Length::Fill)
            .padding(12)
            .style(theme::inset_container(theme::STATUS_WARN));
            root = root.push(confirm);
        }

        scrollable(root).height(Length::Fill).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_builds_updated_config() {
        let base = AppConfig::default();
        let mut state = SettingsPageState::from_config(&base, None);
        state.diag_port = "8443".to_string();
        state.allowed_hosts = "github.com, updates.example.org".to_string();
        let built = state.build_validated_config(&base).unwrap();
        assert_eq!(built.diagnostics.default_port, 8443);
        assert_eq!(built.updates.allowed_hosts.len(), 2);
    }

    #[test]
    fn rejects_invalid_log_size_or_host() {
        let base = AppConfig::default();
        let mut state = SettingsPageState::from_config(&base, None);
        state.max_file_bytes = "128".to_string();
        assert!(state.build_validated_config(&base).is_err());

        state.max_file_bytes = "8192".to_string();
        state.allowed_hosts = "https://github.com/bad".to_string();
        assert!(state.build_validated_config(&base).is_err());
    }
}
