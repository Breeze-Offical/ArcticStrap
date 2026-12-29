//! Roblox management page (Stage 2.2).
//!
//! Covers discovered installations, read-only vs per-user details, official
//! `GlobalBasicSettings_13.xml` reading/backup/restoration with explicit
//! confirmation before overwriting, and `AppConfig` profile CRUD.

use std::path::PathBuf;

use arctic_core::AppConfig;
use arctic_platform::InstallScope;
use arctic_roblox::{BackupRecord, DiscoveryReport, InstalledVersion};
use iced::widget::{column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::components::{
    StatusTone, action_button, danger_button, disabled_button, feedback_banner, info_row,
    primary_button, section_header, status_card,
};
use crate::theme;

/// Messages scoped to the Roblox management page.
#[derive(Debug, Clone)]
pub enum RobloxMsg {
    /// Re-run background Roblox installation discovery.
    RefreshDiscovery,
    /// Select a discovered installation index to inspect details.
    SelectInstallation(usize),
    /// Load official `GlobalBasicSettings_13.xml` preview asynchronously.
    LoadConfig,
    /// Create a backup snapshot of `GlobalBasicSettings_13.xml`.
    BackupConfig,
    /// Refresh available `.bak` backups inside `backups/roblox`.
    RefreshBackups,
    /// Ask for confirmation before restoring a backup file.
    RequestRestore(PathBuf),
    /// Cancel a pending backup restoration.
    CancelRestore,
    /// Confirm and execute restoring the selected backup file.
    ConfirmRestore,
    /// Update the new-profile name input.
    NewProfileNameChanged(String),
    /// Update the new-profile description input.
    NewProfileDescChanged(String),
    /// Create a new profile inside `AppConfig`.
    CreateProfile,
    /// Select an existing profile as active.
    SelectProfile(String),
    /// Update the rename input for the active profile.
    RenameInputChanged(String),
    /// Rename the currently active profile.
    RenameActiveProfile,
    /// Ask for confirmation before deleting a profile.
    RequestDeleteProfile(String),
    /// Cancel a pending profile deletion.
    CancelDeleteProfile,
    /// Confirm and delete the pending profile.
    ConfirmDeleteProfile,
}

/// Async state for the Roblox page.
#[derive(Debug, Clone)]
pub struct RobloxPageState {
    /// Whether installation discovery is running.
    pub scanning: bool,
    /// Latest discovery report if succeeded.
    pub report: Option<DiscoveryReport>,
    /// Last discovery error message.
    pub discovery_error: Option<String>,
    /// Selected installation index inside `report.installations`.
    pub selected_index: Option<usize>,
    /// Loaded `GlobalBasicSettings_13.xml` preview (bounded).
    pub config_preview: Option<String>,
    /// Whether a Roblox config I/O task is currently in flight.
    pub config_busy: bool,
    /// Discovered backup files inside `backups/roblox`.
    pub backups: Vec<PathBuf>,
    /// Backup awaiting explicit user confirmation before restoring.
    pub pending_restore: Option<PathBuf>,
    /// Feedback message shown in a banner (text, tone).
    pub feedback: Option<(String, StatusTone)>,
    /// Input buffer for creating a new profile.
    pub new_profile_name: String,
    /// Input buffer for new profile description.
    pub new_profile_desc: String,
    /// Input buffer for renaming the active profile.
    pub rename_input: String,
    /// Profile awaiting explicit user confirmation before deletion.
    pub pending_delete_profile: Option<String>,
}

impl Default for RobloxPageState {
    fn default() -> Self {
        Self {
            scanning: true,
            report: None,
            discovery_error: None,
            selected_index: None,
            config_preview: None,
            config_busy: false,
            backups: Vec::new(),
            pending_restore: None,
            feedback: None,
            new_profile_name: String::new(),
            new_profile_desc: String::new(),
            rename_input: String::new(),
            pending_delete_profile: None,
        }
    }
}

impl RobloxPageState {
    /// Marks discovery as running.
    pub fn begin_discovery(&mut self) {
        self.scanning = true;
        self.discovery_error = None;
    }

    /// Applies the result of background installation discovery.
    pub fn apply_discovery(&mut self, result: Result<DiscoveryReport, String>) {
        self.scanning = false;
        match result {
            Ok(report) => {
                let default_idx = if report.installations.is_empty() {
                    None
                } else {
                    // Select the latest sorted valid version by default.
                    Some(report.installations.len() - 1)
                };
                self.selected_index = self
                    .selected_index
                    .filter(|&i| i < report.installations.len())
                    .or(default_idx);
                self.report = Some(report);
                self.discovery_error = None;
            }
            Err(err) => {
                self.discovery_error = Some(err);
            }
        }
    }

    /// Applies the result of reading `GlobalBasicSettings_13.xml`.
    pub fn apply_config_loaded(&mut self, result: Result<String, String>) {
        self.config_busy = false;
        match result {
            Ok(xml) => {
                self.config_preview = Some(xml);
                self.feedback = Some((
                    "Loaded official GlobalBasicSettings_13.xml preview.".to_string(),
                    StatusTone::Success,
                ));
            }
            Err(err) => {
                self.feedback = Some((err, StatusTone::Error));
            }
        }
    }

    /// Applies the result of creating a config backup.
    pub fn apply_backup_created(&mut self, result: Result<BackupRecord, String>) {
        self.config_busy = false;
        match result {
            Ok(record) => {
                self.feedback = Some((
                    format!("Backup saved to {}", record.backup_path.display()),
                    StatusTone::Success,
                ));
            }
            Err(err) => {
                self.feedback = Some((err, StatusTone::Error));
            }
        }
    }

    /// Applies the list of available backups.
    pub fn apply_backups_listed(&mut self, result: Result<Vec<PathBuf>, String>) {
        match result {
            Ok(list) => self.backups = list,
            Err(err) => self.feedback = Some((err, StatusTone::Error)),
        }
    }

    /// Applies the result of restoring a backup.
    pub fn apply_restore_result(&mut self, result: Result<(), String>) {
        self.config_busy = false;
        self.pending_restore = None;
        match result {
            Ok(()) => {
                self.feedback = Some((
                    "Restored GlobalBasicSettings_13.xml from selected backup.".to_string(),
                    StatusTone::Success,
                ));
            }
            Err(err) => {
                self.feedback = Some((err, StatusTone::Error));
            }
        }
    }

    /// Returns the currently selected installation metadata, if any.
    pub fn selected_installation(&self) -> Option<&InstalledVersion> {
        let report = self.report.as_ref()?;
        let idx = self.selected_index?;
        report.installations.get(idx)
    }

    /// Renders the complete Stage 2.2 Roblox management page.
    pub fn view<'a, M: Clone + 'a>(
        &'a self,
        config: &'a AppConfig,
        wrap: impl Fn(RobloxMsg) -> M + Copy + 'a,
    ) -> Element<'a, M> {
        let mut root = column![section_header(
            "Roblox Player Management",
            "Official Roblox installation discovery, safe config backups, and user profiles.",
        )]
        .spacing(16)
        .width(Length::Fill);

        if let Some((msg, tone)) = &self.feedback {
            root = root.push(feedback_banner(msg, *tone));
        }

        let top_row = row![self.view_installations_card(wrap), self.view_details_card(),]
            .spacing(16)
            .width(Length::Fill)
            .align_y(Alignment::Start);

        root = root
            .push(top_row)
            .push(self.view_config_card(wrap))
            .push(self.view_profiles_card(config, wrap));

        scrollable(root).height(Length::Fill).into()
    }

    fn view_installations_card<'a, M: Clone + 'a>(
        &'a self,
        wrap: impl Fn(RobloxMsg) -> M + Copy + 'a,
    ) -> Element<'a, M> {
        let (badge, tone) = if self.scanning {
            ("Scanning...", StatusTone::Info)
        } else if self.discovery_error.is_some() {
            ("Error", StatusTone::Error)
        } else if self
            .report
            .as_ref()
            .is_some_and(|r| !r.installations.is_empty())
        {
            ("Discovered", StatusTone::Success)
        } else {
            ("Not Found", StatusTone::Warning)
        };

        let mut body = column![].spacing(8).width(Length::Fill);

        if let Some(err) = &self.discovery_error {
            body = body.push(text(err).size(13).color(theme::STATUS_ERROR));
        } else if let Some(report) = &self.report {
            if report.installations.is_empty() {
                body = body.push(
                    text("No valid Roblox Player installations discovered across checked roots.")
                        .size(13)
                        .color(theme::TEXT_MUTED),
                );
            } else {
                let latest_idx = report.installations.len() - 1;
                for (idx, inst) in report.installations.iter().enumerate() {
                    let is_selected = self.selected_index == Some(idx);
                    let scope_label = match inst.scope {
                        InstallScope::PerUser => "Per-user",
                        InstallScope::MachineWide => "Machine-wide",
                    };
                    let suffix = if idx == latest_idx { " (latest)" } else { "" };
                    let label = format!("{}{suffix} — {scope_label}", inst.version);
                    let btn = iced::widget::button(text(label).size(13))
                        .width(Length::Fill)
                        .padding([7, 10])
                        .style(theme::nav_button(is_selected))
                        .on_press(wrap(RobloxMsg::SelectInstallation(idx)));
                    body = body.push(btn);
                }
            }

            if !report.warnings.is_empty() {
                body = body.push(
                    text(format!("{} discovery warning(s).", report.warnings.len()))
                        .size(12)
                        .color(theme::STATUS_WARN),
                );
            }
        } else {
            body = body.push(
                text("Scanning official Roblox installation roots...")
                    .size(13)
                    .color(theme::TEXT_MUTED),
            );
        }

        let refresh_btn = if self.scanning {
            disabled_button("Refreshing...")
        } else {
            action_button("Refresh Installations", wrap(RobloxMsg::RefreshDiscovery))
        };
        body = body.push(refresh_btn);

        status_card("Discovered Installations", badge, tone, body.into())
    }

    fn view_details_card<'a, M: 'a>(&'a self) -> Element<'a, M> {
        let Some(inst) = self.selected_installation() else {
            let empty = text("Select a discovered installation to inspect read-only details.")
                .size(13)
                .color(theme::TEXT_MUTED);
            return status_card(
                "Installation Details",
                "None Selected",
                StatusTone::Muted,
                empty.into(),
            );
        };

        let (scope_label, access_label, tone) = match inst.scope {
            InstallScope::PerUser => (
                "Per-user installation",
                "User-writable root (ArcticStrap does not modify binaries)",
                StatusTone::Success,
            ),
            InstallScope::MachineWide => (
                "Machine-wide installation",
                "Read-only for standard users (no elevation performed)",
                StatusTone::Warning,
            ),
        };

        let exe_label = inst
            .executable_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "RobloxPlayerBeta.exe not found".to_string());

        let body = column![
            info_row("Version", inst.version.to_string(), theme::TEXT_PRIMARY),
            info_row("Scope", scope_label.to_string(), tone.color()),
            info_row("Access Policy", access_label.to_string(), theme::TEXT_MUTED),
            info_row(
                "Directory",
                inst.install_dir.display().to_string(),
                theme::TEXT_MUTED,
            ),
            info_row("Executable", exe_label, theme::TEXT_PRIMARY),
            text("ArcticStrap never modifies, patches, or injects into official Roblox files.")
                .size(12)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(8)
        .width(Length::Fill);

        status_card("Installation Details", scope_label, tone, body.into())
    }

    fn view_config_card<'a, M: Clone + 'a>(
        &'a self,
        wrap: impl Fn(RobloxMsg) -> M + Copy + 'a,
    ) -> Element<'a, M> {
        let actions = if self.config_busy {
            row![
                disabled_button("Working..."),
                disabled_button("Create Backup"),
                disabled_button("Refresh Backups"),
            ]
            .spacing(8)
        } else {
            row![
                primary_button("Read Official Config", wrap(RobloxMsg::LoadConfig)),
                action_button("Create Backup", wrap(RobloxMsg::BackupConfig)),
                action_button("Refresh Backups", wrap(RobloxMsg::RefreshBackups)),
            ]
            .spacing(8)
        };

        let mut body = column![
            text(
                "Only official GlobalBasicSettings_13.xml backup, inspection, and confirmed \
                 restoration are supported. Undocumented FFlags or auth files are never touched.",
            )
            .size(12)
            .color(theme::TEXT_MUTED),
            actions,
        ]
        .spacing(10)
        .width(Length::Fill);

        if let Some(preview) = &self.config_preview {
            let truncated: String = preview.chars().take(1_200).collect();
            let note = if preview.len() > truncated.len() {
                format!(
                    "Showing first {} characters (bounded preview).",
                    truncated.len()
                )
            } else {
                format!("Loaded {} bytes.", preview.len())
            };
            body = body
                .push(text(note).size(12).color(theme::TEXT_MUTED))
                .push(
                    container(text(truncated).size(12).color(theme::TEXT_PRIMARY))
                        .width(Length::Fill)
                        .padding(10)
                        .style(theme::inset_container(theme::BORDER_SUBTLE)),
                );
        }

        if let Some(pending) = &self.pending_restore {
            let confirm_box = container(
                column![
                    text(format!(
                        "Confirm overwriting GlobalBasicSettings_13.xml with backup '{}'?",
                        pending.display()
                    ))
                    .size(13)
                    .color(theme::STATUS_WARN),
                    row![
                        danger_button("Confirm Restore", wrap(RobloxMsg::ConfirmRestore)),
                        action_button("Cancel", wrap(RobloxMsg::CancelRestore)),
                    ]
                    .spacing(8),
                ]
                .spacing(8),
            )
            .width(Length::Fill)
            .padding(12)
            .style(theme::inset_container(theme::STATUS_WARN));
            body = body.push(confirm_box);
        }

        if self.backups.is_empty() {
            body = body.push(
                text("No configuration backups found in backups/roblox.")
                    .size(12)
                    .color(theme::TEXT_MUTED),
            );
        } else {
            body = body.push(
                text("Available Backups:")
                    .size(13)
                    .color(theme::TEXT_PRIMARY),
            );
            for backup in &self.backups {
                let name = backup
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("backup.bak");
                let backup_row = row![
                    text(name)
                        .size(12)
                        .color(theme::TEXT_MUTED)
                        .width(Length::Fill),
                    action_button(
                        "Restore...",
                        wrap(RobloxMsg::RequestRestore(backup.clone()))
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center);
                body = body.push(backup_row);
            }
        }

        let badge = if self.backups.is_empty() {
            "No Backups"
        } else {
            "Backups Ready"
        };
        let tone = if self.backups.is_empty() {
            StatusTone::Muted
        } else {
            StatusTone::Info
        };

        status_card("Official Configuration & Backups", badge, tone, body.into())
    }

    fn view_profiles_card<'a, M: Clone + 'a>(
        &'a self,
        config: &'a AppConfig,
        wrap: impl Fn(RobloxMsg) -> M + Copy + 'a,
    ) -> Element<'a, M> {
        let mut body = column![].spacing(10).width(Length::Fill);

        for (name, settings) in &config.profiles {
            let is_active = name == &config.active_profile;
            let select_label = if is_active { "Active" } else { "Select" };
            let select_btn = if is_active {
                disabled_button(select_label)
            } else {
                action_button(select_label, wrap(RobloxMsg::SelectProfile(name.clone())))
            };

            let delete_btn = if config.profiles.len() > 1 {
                action_button(
                    "Delete...",
                    wrap(RobloxMsg::RequestDeleteProfile(name.clone())),
                )
            } else {
                disabled_button("Delete")
            };

            let profile_row = row![
                column![
                    text(name).size(13).color(if is_active {
                        theme::ACCENT
                    } else {
                        theme::TEXT_PRIMARY
                    }),
                    text(&settings.description)
                        .size(12)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(2)
                .width(Length::Fill),
                select_btn,
                delete_btn,
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            body = body.push(profile_row);
        }

        if let Some(target) = &self.pending_delete_profile {
            let confirm = container(
                column![
                    text(format!("Confirm deleting profile '{target}'?"))
                        .size(13)
                        .color(theme::STATUS_WARN),
                    row![
                        danger_button("Confirm Delete", wrap(RobloxMsg::ConfirmDeleteProfile)),
                        action_button("Cancel", wrap(RobloxMsg::CancelDeleteProfile)),
                    ]
                    .spacing(8),
                ]
                .spacing(8),
            )
            .width(Length::Fill)
            .padding(12)
            .style(theme::inset_container(theme::STATUS_WARN));
            body = body.push(confirm);
        }

        let create_row = row![
            text_input("New profile name", &self.new_profile_name)
                .on_input(move |v| wrap(RobloxMsg::NewProfileNameChanged(v)))
                .padding(8)
                .size(13)
                .style(theme::input_style)
                .width(Length::FillPortion(2)),
            text_input("Description (optional)", &self.new_profile_desc)
                .on_input(move |v| wrap(RobloxMsg::NewProfileDescChanged(v)))
                .padding(8)
                .size(13)
                .style(theme::input_style)
                .width(Length::FillPortion(3)),
            primary_button("Create Profile", wrap(RobloxMsg::CreateProfile)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let rename_row = row![
            text_input("Rename active profile", &self.rename_input)
                .on_input(move |v| wrap(RobloxMsg::RenameInputChanged(v)))
                .padding(8)
                .size(13)
                .style(theme::input_style)
                .width(Length::Fill),
            action_button("Rename Active", wrap(RobloxMsg::RenameActiveProfile)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        body = body.push(create_row).push(rename_row);

        status_card(
            "Configuration Profiles",
            "Active",
            StatusTone::Info,
            body.into(),
        )
    }
}

#[cfg(test)]
mod tests {
    use arctic_roblox::RobloxVersion;

    use super::*;

    #[test]
    fn selects_latest_installation_by_default() {
        let mut state = RobloxPageState::default();
        let report = DiscoveryReport {
            roots_checked: vec![],
            installations: vec![
                InstalledVersion {
                    version: RobloxVersion::parse("version-0000000000000001").unwrap(),
                    scope: InstallScope::MachineWide,
                    user_writable: false,
                    install_dir: PathBuf::from("/opt/v1"),
                    executable_path: None,
                },
                InstalledVersion {
                    version: RobloxVersion::parse("version-0000000000000002").unwrap(),
                    scope: InstallScope::PerUser,
                    user_writable: true,
                    install_dir: PathBuf::from("/opt/v2"),
                    executable_path: None,
                },
            ],
            warnings: vec![],
        };
        state.apply_discovery(Ok(report));
        assert_eq!(state.selected_index, Some(1));
        assert_eq!(
            state.selected_installation().unwrap().version.as_str(),
            "version-0000000000000002"
        );
    }

    #[test]
    fn tracks_discovery_errors() {
        let mut state = RobloxPageState::default();
        state.apply_discovery(Err("root inaccessible".to_string()));
        assert!(!state.scanning);
        assert_eq!(state.discovery_error.as_deref(), Some("root inaccessible"));
    }
}
