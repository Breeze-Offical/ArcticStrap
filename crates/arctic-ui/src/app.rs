//! Full Iced 0.13 application state, routing, subscriptions, and backend task
//! integration (Stages 2.0–2.5).

use std::path::PathBuf;

use arctic_core::config::MAX_APP_CONFIG_BYTES;
use arctic_core::{
    APP_NAME, AppConfig, LogConfig, LogLevel, LogSnapshot, MAX_LOG_VIEW_BYTES, ORG_NAME,
    init_logger, read_log_tail,
};
use arctic_net::{DiagnosticReport, DiagnosticsConfig, run_diagnostics};
use arctic_platform::safe_fs;
use arctic_platform::{Platform, current_platform};
use arctic_roblox::{
    BackupRecord, DiscoveryReport, backup_basic_settings, discover_installations, list_backups,
    read_basic_settings, restore_basic_settings,
};
use arctic_updater::{UpdateStatus, offline_status};
use iced::keyboard::{self, Key};
use iced::widget::{button, column, container, horizontal_rule, row, text, vertical_rule};
use iced::{Alignment, Element, Length, Size, Subscription, Task, Theme};

use crate::components::{StatusTone, action_button};
use crate::pages::dashboard::DashboardState;
use crate::pages::logs::{LogsMsg, LogsPageState};
use crate::pages::network::{NetworkMsg, NetworkPageState};
use crate::pages::roblox::{RobloxMsg, RobloxPageState};
use crate::pages::settings::{SettingsMsg, SettingsPageState};
use crate::pages::updates::view_updates;
use crate::route::Page;
use crate::theme;

const CONFIG_FILE_NAME: &str = "config.json";
const LOG_FILE_NAME: &str = "arcticstrap.log";

/// Default initial window size for the ArcticStrap launcher shell.
pub const DEFAULT_WINDOW_SIZE: Size = Size::new(1120.0, 720.0);

/// Messages handled by [`ArcticStrapApp`].
#[derive(Debug, Clone)]
pub enum Message {
    /// Switch the currently displayed top-level page.
    Navigate(Page),
    /// Return to the previous page in navigation history.
    NavigateBack,
    /// Trigger a non-blocking refresh of official Roblox installation discovery.
    RefreshRoblox,
    /// Result returned from background Roblox discovery.
    RobloxDiscovered(Result<DiscoveryReport, String>),
    /// Scoped message from the Roblox management page.
    Roblox(RobloxMsg),
    /// Result from reading `GlobalBasicSettings_13.xml`.
    RobloxConfigLoaded(Result<String, String>),
    /// Result from creating a Roblox config backup.
    RobloxBackupCreated(Result<BackupRecord, String>),
    /// Result from listing Roblox config backups.
    RobloxBackupsListed(Result<Vec<PathBuf>, String>),
    /// Result from restoring a Roblox config backup.
    RobloxConfigRestored(Result<(), String>),
    /// Scoped message from the Network diagnostics page.
    Network(NetworkMsg),
    /// Result from running independent DNS/TCP diagnostics.
    NetworkFinished(Result<DiagnosticReport, String>),
    /// Scoped message from the Settings page.
    Settings(SettingsMsg),
    /// Result from atomically saving `config.json`.
    ConfigSaved(Result<String, String>),
    /// Scoped message from the Logs page.
    Logs(LogsMsg),
    /// Result from reading the bounded tail of the rotating log file.
    LogsLoaded(Result<LogSnapshot, String>),
}

/// Root Iced application state for ArcticStrap.
#[derive(Debug, Clone)]
pub struct ArcticStrapApp {
    /// Currently selected navigation page.
    active_page: Page,
    /// Simple back-navigation stack.
    history: Vec<Page>,
    /// Active validated persistent configuration.
    config: AppConfig,
    /// Dashboard overview state.
    dashboard: DashboardState,
    /// Roblox management page state.
    roblox: RobloxPageState,
    /// Network diagnostics page state.
    network: NetworkPageState,
    /// Settings page draft state.
    settings: SettingsPageState,
    /// Honest updater status summary.
    update_status: UpdateStatus,
    /// Log viewer state.
    logs: LogsPageState,
}

impl ArcticStrapApp {
    /// Creates initial state, loads config safely without overwriting corrupt
    /// files, configures GUI-safe logging, and starts non-blocking discovery.
    pub fn new() -> (Self, Task<Message>) {
        let platform = current_platform();
        let (config, load_warning) = load_config_safely(&platform);
        configure_gui_logging(&platform, &config);

        let dashboard = DashboardState::from_platform(&platform);
        let roblox = RobloxPageState::default();
        let network = NetworkPageState::from_settings(&config.diagnostics);
        let settings = SettingsPageState::from_config(&config, load_warning);
        let update_status = offline_status(env!("CARGO_PKG_VERSION"));
        let logs = LogsPageState::default();

        let app = Self {
            active_page: Page::default(),
            history: Vec::new(),
            config,
            dashboard,
            roblox,
            network,
            settings,
            update_status,
            logs,
        };

        let startup = Task::batch([discover_roblox_task(), list_backups_task()]);
        (app, startup)
    }

    /// Returns the currently active navigation page.
    pub fn active_page(&self) -> Page {
        self.active_page
    }

    /// Returns a reference to the current dashboard state.
    pub fn dashboard(&self) -> &DashboardState {
        &self.dashboard
    }

    /// Window title displayed by the operating system.
    pub fn title(&self) -> String {
        format!("{APP_NAME} — {ORG_NAME}")
    }

    /// Active Iced theme.
    pub fn theme(&self) -> Theme {
        Theme::Dark
    }

    /// Keyboard navigation shortcuts (`Ctrl+1`..`Ctrl+6`).
    pub fn subscription(&self) -> Subscription<Message> {
        keyboard::on_key_press(|key, modifiers| {
            if !modifiers.command() {
                return None;
            }
            match key.as_ref() {
                Key::Character("1") => Some(Message::Navigate(Page::Dashboard)),
                Key::Character("2") => Some(Message::Navigate(Page::Roblox)),
                Key::Character("3") => Some(Message::Navigate(Page::Network)),
                Key::Character("4") => Some(Message::Navigate(Page::Settings)),
                Key::Character("5") => Some(Message::Navigate(Page::Updates)),
                Key::Character("6") => Some(Message::Navigate(Page::Logs)),
                _ => None,
            }
        })
    }

    /// Processes a single UI message without blocking the render thread.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(page) => {
                if page != self.active_page {
                    self.history.push(self.active_page);
                    if self.history.len() > 20 {
                        self.history.remove(0);
                    }
                    self.active_page = page;
                }
                if page == Page::Logs && self.logs.snapshot.is_none() && !self.logs.loading {
                    self.logs.begin_load();
                    return load_logs_task();
                }
                Task::none()
            }
            Message::NavigateBack => {
                if let Some(prev) = self.history.pop() {
                    self.active_page = prev;
                }
                Task::none()
            }
            Message::RefreshRoblox => {
                self.dashboard.begin_roblox_refresh();
                self.roblox.begin_discovery();
                discover_roblox_task()
            }
            Message::RobloxDiscovered(result) => {
                self.dashboard.apply_roblox_result(result.clone());
                self.roblox.apply_discovery(result);
                Task::none()
            }
            Message::Roblox(msg) => self.handle_roblox_msg(msg),
            Message::RobloxConfigLoaded(result) => {
                self.roblox.apply_config_loaded(result);
                Task::none()
            }
            Message::RobloxBackupCreated(result) => {
                let ok = result.is_ok();
                self.roblox.apply_backup_created(result);
                if ok {
                    list_backups_task()
                } else {
                    Task::none()
                }
            }
            Message::RobloxBackupsListed(result) => {
                self.roblox.apply_backups_listed(result);
                Task::none()
            }
            Message::RobloxConfigRestored(result) => {
                self.roblox.apply_restore_result(result);
                Task::none()
            }
            Message::Network(msg) => self.handle_network_msg(msg),
            Message::NetworkFinished(result) => {
                let overview = self.network.apply_result(result);
                self.dashboard.network = overview;
                Task::none()
            }
            Message::Settings(msg) => self.handle_settings_msg(msg),
            Message::ConfigSaved(result) => {
                self.settings.apply_save_result(result);
                Task::none()
            }
            Message::Logs(LogsMsg::Refresh) => {
                self.logs.begin_load();
                load_logs_task()
            }
            Message::LogsLoaded(result) => {
                self.logs.apply_result(result);
                Task::none()
            }
        }
    }

    fn handle_roblox_msg(&mut self, msg: RobloxMsg) -> Task<Message> {
        match msg {
            RobloxMsg::RefreshDiscovery => {
                self.dashboard.begin_roblox_refresh();
                self.roblox.begin_discovery();
                discover_roblox_task()
            }
            RobloxMsg::SelectInstallation(idx) => {
                self.roblox.selected_index = Some(idx);
                Task::none()
            }
            RobloxMsg::LoadConfig => {
                self.roblox.config_busy = true;
                read_roblox_config_task()
            }
            RobloxMsg::BackupConfig => {
                self.roblox.config_busy = true;
                backup_roblox_config_task()
            }
            RobloxMsg::RefreshBackups => list_backups_task(),
            RobloxMsg::RequestRestore(path) => {
                self.roblox.pending_restore = Some(path);
                Task::none()
            }
            RobloxMsg::CancelRestore => {
                self.roblox.pending_restore = None;
                Task::none()
            }
            RobloxMsg::ConfirmRestore => {
                if let Some(path) = self.roblox.pending_restore.take() {
                    self.roblox.config_busy = true;
                    restore_roblox_config_task(path)
                } else {
                    Task::none()
                }
            }
            RobloxMsg::NewProfileNameChanged(v) => {
                self.roblox.new_profile_name = v;
                Task::none()
            }
            RobloxMsg::NewProfileDescChanged(v) => {
                self.roblox.new_profile_desc = v;
                Task::none()
            }
            RobloxMsg::CreateProfile => {
                let name = self.roblox.new_profile_name.clone();
                let desc = self.roblox.new_profile_desc.clone();
                match self.config.create_profile(&name, &desc) {
                    Ok(created) => {
                        self.roblox.new_profile_name.clear();
                        self.roblox.new_profile_desc.clear();
                        self.roblox.feedback = Some((
                            format!("Created profile '{created}'."),
                            StatusTone::Success,
                        ));
                        save_config_task(self.config.clone())
                    }
                    Err(err) => {
                        self.roblox.feedback = Some((err.to_string(), StatusTone::Error));
                        Task::none()
                    }
                }
            }
            RobloxMsg::SelectProfile(name) => match self.config.select_profile(&name) {
                Ok(()) => {
                    self.roblox.feedback = Some((
                        format!("Active profile set to '{name}'."),
                        StatusTone::Success,
                    ));
                    save_config_task(self.config.clone())
                }
                Err(err) => {
                    self.roblox.feedback = Some((err.to_string(), StatusTone::Error));
                    Task::none()
                }
            },
            RobloxMsg::RenameInputChanged(v) => {
                self.roblox.rename_input = v;
                Task::none()
            }
            RobloxMsg::RenameActiveProfile => {
                let current = self.config.active_profile.clone();
                let next = self.roblox.rename_input.clone();
                match self.config.rename_profile(&current, &next) {
                    Ok(renamed) => {
                        self.roblox.rename_input.clear();
                        self.roblox.feedback = Some((
                            format!("Renamed '{current}' to '{renamed}'."),
                            StatusTone::Success,
                        ));
                        save_config_task(self.config.clone())
                    }
                    Err(err) => {
                        self.roblox.feedback = Some((err.to_string(), StatusTone::Error));
                        Task::none()
                    }
                }
            }
            RobloxMsg::RequestDeleteProfile(name) => {
                self.roblox.pending_delete_profile = Some(name);
                Task::none()
            }
            RobloxMsg::CancelDeleteProfile => {
                self.roblox.pending_delete_profile = None;
                Task::none()
            }
            RobloxMsg::ConfirmDeleteProfile => {
                if let Some(target) = self.roblox.pending_delete_profile.take() {
                    match self.config.delete_profile(&target) {
                        Ok(()) => {
                            self.roblox.feedback = Some((
                                format!("Deleted profile '{target}'."),
                                StatusTone::Success,
                            ));
                            save_config_task(self.config.clone())
                        }
                        Err(err) => {
                            self.roblox.feedback = Some((err.to_string(), StatusTone::Error));
                            Task::none()
                        }
                    }
                } else {
                    Task::none()
                }
            }
        }
    }

    fn handle_network_msg(&mut self, msg: NetworkMsg) -> Task<Message> {
        match msg {
            NetworkMsg::HostChanged(v) => {
                self.network.host_input = v;
                Task::none()
            }
            NetworkMsg::PortChanged(v) => {
                self.network.port_input = v;
                Task::none()
            }
            NetworkMsg::SamplesChanged(v) => {
                self.network.samples_input = v;
                Task::none()
            }
            NetworkMsg::RunDiagnostics => match self.network.build_config() {
                Ok(cfg) => {
                    self.network.begin_run();
                    run_diagnostics_task(cfg)
                }
                Err(err) => {
                    self.network.error = Some(err);
                    Task::none()
                }
            },
        }
    }

    fn handle_settings_msg(&mut self, msg: SettingsMsg) -> Task<Message> {
        match msg {
            SettingsMsg::Save => match self.settings.build_validated_config(&self.config) {
                Ok(next) => {
                    self.config = next.clone();
                    self.network.timeout_ms = next.diagnostics.default_timeout_ms;
                    self.settings.saving = true;
                    configure_gui_logging(&current_platform(), &self.config);
                    save_config_task(next)
                }
                Err(err) => {
                    self.settings.feedback = Some((err, StatusTone::Error));
                    Task::none()
                }
            },
            SettingsMsg::ConfirmReset => {
                let defaults = AppConfig::default();
                self.config = defaults.clone();
                self.settings = SettingsPageState::from_config(&defaults, None);
                self.settings.saving = true;
                self.network = NetworkPageState::from_settings(&defaults.diagnostics);
                configure_gui_logging(&current_platform(), &self.config);
                save_config_task(defaults)
            }
            other => {
                self.settings.apply_input(&other);
                Task::none()
            }
        }
    }

    /// Renders the application shell and active page view.
    pub fn view(&self) -> Element<'_, Message> {
        let brand = column![
            text(APP_NAME).size(20).color(theme::TEXT_PRIMARY),
            text(format!("v{}", env!("CARGO_PKG_VERSION")))
                .size(12)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(2);

        let mut nav_col = column![brand, horizontal_rule(1)].spacing(8);
        for page in Page::ALL {
            let active = page == self.active_page;
            let btn_label = row![
                text(page.label()).size(14).width(Length::Fill),
                text(page.shortcut_hint()).size(11).color(theme::TEXT_MUTED),
            ]
            .align_y(Alignment::Center)
            .width(Length::Fill);

            let btn = button(btn_label)
                .width(Length::Fill)
                .padding([8, 12])
                .style(theme::nav_button(active))
                .on_press(Message::Navigate(page));
            nav_col = nav_col.push(btn);
        }

        nav_col = nav_col.push(
            container(
                text(format!("Profile: {}", self.config.active_profile))
                    .size(12)
                    .color(theme::TEXT_MUTED),
            )
            .padding([12, 4]),
        );

        let sidebar = container(nav_col)
            .width(Length::Fixed(225.0))
            .height(Length::Fill)
            .padding(16)
            .style(theme::sidebar_container);

        let title_col = column![
            text(self.active_page.label())
                .size(26)
                .color(theme::TEXT_PRIMARY),
            text(self.active_page.subtitle())
                .size(13)
                .color(theme::TEXT_MUTED),
        ]
        .spacing(4)
        .width(Length::Fill);

        let header = if self.history.is_empty() {
            row![title_col].align_y(Alignment::Center)
        } else {
            row![title_col, action_button("Back", Message::NavigateBack)]
                .spacing(12)
                .align_y(Alignment::Center)
        };

        let page_content: Element<'_, Message> = match self.active_page {
            Page::Dashboard => self
                .dashboard
                .view(Message::Navigate, Message::RefreshRoblox),
            Page::Roblox => self.roblox.view(&self.config, Message::Roblox),
            Page::Network => self.network.view(Message::Network),
            Page::Settings => self.settings.view(Message::Settings),
            Page::Updates => view_updates(&self.update_status, &self.config.updates),
            Page::Logs => self.logs.view(Message::Logs),
        };

        let main_area = container(
            column![header, horizontal_rule(1), page_content]
                .spacing(16)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(24);

        let layout = row![sidebar, vertical_rule(1), main_area]
            .height(Length::Fill)
            .width(Length::Fill)
            .align_y(Alignment::Start);

        container(layout)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::root_container)
            .into()
    }
}

fn load_config_safely(platform: &dyn Platform) -> (AppConfig, Option<String>) {
    let path = match platform.data_dir() {
        Ok(dir) => dir.join(CONFIG_FILE_NAME),
        Err(err) => {
            return (
                AppConfig::default(),
                Some(format!(
                    "Could not resolve data directory ({err}); using defaults in memory."
                )),
            );
        }
    };

    if !path.exists() {
        return (AppConfig::default(), None);
    }

    let res = (|| -> Result<AppConfig, String> {
        let bytes = safe_fs::read_bounded(&path, MAX_APP_CONFIG_BYTES).map_err(|e| e.to_string())?;
        let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
        AppConfig::from_json_str(&text).map_err(|e| e.to_string())
    })();

    match res {
        Ok(cfg) => (cfg, None),
        Err(err) => (
            AppConfig::default(),
            Some(format!(
                "Loaded defaults because '{}' could not be read ({err}). Existing file was NOT overwritten.",
                path.display()
            )),
        ),
    }
}

fn configure_gui_logging(platform: &dyn Platform, config: &AppConfig) {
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
        stderr_enabled: cfg!(not(target_os = "windows")),
        file_path,
        max_file_bytes: config.logging.max_file_bytes,
    });
}

fn discover_roblox_task() -> Task<Message> {
    Task::perform(
        async move {
            let platform = current_platform();
            discover_installations(&platform).map_err(|err| err.to_string())
        },
        Message::RobloxDiscovered,
    )
}

fn read_roblox_config_task() -> Task<Message> {
    Task::perform(
        async move {
            let platform = current_platform();
            read_basic_settings(&platform).map_err(|err| err.to_string())
        },
        Message::RobloxConfigLoaded,
    )
}

fn backup_roblox_config_task() -> Task<Message> {
    Task::perform(
        async move {
            let platform = current_platform();
            backup_basic_settings(&platform).map_err(|err| err.to_string())
        },
        Message::RobloxBackupCreated,
    )
}

fn list_backups_task() -> Task<Message> {
    Task::perform(
        async move {
            let platform = current_platform();
            list_backups(&platform).map_err(|err| err.to_string())
        },
        Message::RobloxBackupsListed,
    )
}

fn restore_roblox_config_task(backup_path: PathBuf) -> Task<Message> {
    Task::perform(
        async move {
            let platform = current_platform();
            restore_basic_settings(&platform, &backup_path).map_err(|err| err.to_string())
        },
        Message::RobloxConfigRestored,
    )
}

fn run_diagnostics_task(cfg: DiagnosticsConfig) -> Task<Message> {
    Task::perform(
        async move { run_diagnostics(&cfg).map_err(|err| err.to_string()) },
        Message::NetworkFinished,
    )
}

fn save_config_task(config: AppConfig) -> Task<Message> {
    Task::perform(
        async move {
            let platform = current_platform();
            let path = platform
                .data_dir()
                .map_err(|e| e.to_string())?
                .join(CONFIG_FILE_NAME);
            let json = config.to_json_pretty().map_err(|e| e.to_string())?;
            safe_fs::atomic_write(&path, json.as_bytes()).map_err(|e| e.to_string())?;
            Ok(path.display().to_string())
        },
        Message::ConfigSaved,
    )
}

fn load_logs_task() -> Task<Message> {
    Task::perform(
        async move {
            let platform = current_platform();
            let path = platform
                .logs_dir()
                .map_err(|e| e.to_string())?
                .join(LOG_FILE_NAME);
            read_log_tail(&path, MAX_LOG_VIEW_BYTES).map_err(|e| e.to_string())
        },
        Message::LogsLoaded,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::dashboard::RobloxLoadState;

    #[test]
    fn navigate_and_back_history_work() {
        let (mut app, _task) = ArcticStrapApp::new();
        assert_eq!(app.active_page(), Page::Dashboard);
        let _ = app.update(Message::Navigate(Page::Network));
        assert_eq!(app.active_page(), Page::Network);
        let _ = app.update(Message::Navigate(Page::Updates));
        assert_eq!(app.active_page(), Page::Updates);
        let _ = app.update(Message::NavigateBack);
        assert_eq!(app.active_page(), Page::Network);
    }

    #[test]
    fn roblox_discovered_updates_dashboard_state() {
        let (mut app, _task) = ArcticStrapApp::new();
        let _ = app.update(Message::RobloxDiscovered(Err("io failure".to_string())));
        assert_eq!(
            app.dashboard().roblox,
            RobloxLoadState::Error("io failure".to_string())
        );
    }
}
