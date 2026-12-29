//! Dashboard page state, backend summary mapping, and Iced view (Stage 2.1).
//!
//! Displays honest system, Roblox installation, and network diagnostic status
//! using reusable UI components. No blocking filesystem or network work runs
//! inside `view()`.

use arctic_platform::{InstallScope, Platform};
use arctic_roblox::DiscoveryReport;
use iced::widget::{column, row, scrollable, text};
use iced::{Alignment, Element, Length};

use crate::components::{
    StatusTone, action_button, disabled_button, info_row, section_header, status_card,
};
use crate::route::Page;
use crate::theme;

/// System and platform metadata captured once from `arctic-platform`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemOverview {
    /// Active platform backend name.
    pub platform_name: &'static str,
    /// Whether this host is a supported Windows runtime.
    pub supported_runtime: bool,
    /// Host operating system name.
    pub os_name: String,
    /// Target CPU architecture.
    pub arch: String,
    /// WOW64 status label when applicable.
    pub wow64_label: String,
    /// Exact Windows version label, or an explicit unavailable message.
    pub windows_version_label: String,
    /// Optional explanatory note for unavailable OS version details.
    pub version_note: Option<String>,
    /// Data directory path or explicit error string.
    pub data_dir_label: String,
    /// Logs directory path or explicit error string.
    pub logs_dir_label: String,
}

impl SystemOverview {
    /// Captures a read-only overview from the active [`Platform`] implementation.
    pub fn from_platform(platform: &dyn Platform) -> Self {
        let os_info = platform.os_info();
        let wow64_label = match os_info.is_wow64 {
            Some(true) => "Yes (WOW64 emulation)".to_string(),
            Some(false) => "No (native)".to_string(),
            None => "Not applicable / unavailable".to_string(),
        };

        let windows_version_label = match os_info.windows_version {
            Some(ver) => match ver.display_version {
                Some(display) => format!("{}.{}.{} ({display})", ver.major, ver.minor, ver.build),
                None => format!("{}.{}.{}", ver.major, ver.minor, ver.build),
            },
            None => "Unavailable".to_string(),
        };

        let data_dir_label = platform
            .data_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|e| format!("Unavailable ({e})"));
        let logs_dir_label = platform
            .logs_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|e| format!("Unavailable ({e})"));

        Self {
            platform_name: platform.name(),
            supported_runtime: platform.is_supported_runtime(),
            os_name: os_info.os_name,
            arch: os_info.arch,
            wow64_label,
            windows_version_label,
            version_note: os_info.version_note,
            data_dir_label,
            logs_dir_label,
        }
    }
}

/// Condensed summary of an official Roblox Player discovery scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RobloxSummary {
    /// Number of valid Roblox version directories discovered.
    pub discovered_count: usize,
    /// Number of candidate installation roots inspected.
    pub roots_checked: usize,
    /// Selected representative version string (latest sorted valid version).
    pub primary_version: Option<String>,
    /// Installation scope label of the representative installation.
    pub primary_scope: Option<String>,
    /// Whether `RobloxPlayerBeta.exe` exists for the representative installation.
    pub has_executable: bool,
    /// Non-fatal warnings reported during discovery.
    pub warnings: Vec<String>,
}

impl RobloxSummary {
    /// Builds a presentation summary directly from [`DiscoveryReport`].
    pub fn from_report(report: &DiscoveryReport) -> Self {
        let primary = report.installations.last();
        let primary_scope = primary.map(|inst| match inst.scope {
            InstallScope::PerUser => "Per-user".to_string(),
            InstallScope::MachineWide => "Machine-wide".to_string(),
        });

        Self {
            discovered_count: report.installations.len(),
            roots_checked: report.roots_checked.len(),
            primary_version: primary.map(|inst| inst.version.to_string()),
            primary_scope,
            has_executable: primary.is_some_and(|inst| inst.executable_path.is_some()),
            warnings: report.warnings.clone(),
        }
    }
}

/// Loading lifecycle for asynchronous Roblox installation discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RobloxLoadState {
    /// Background discovery scan is currently running.
    Loading,
    /// Background discovery scan completed successfully.
    Loaded(RobloxSummary),
    /// Background discovery scan failed with a clear error message.
    Error(String),
}

/// Honest status summary for independent network diagnostics.
///
/// Always distinguishes untested diagnostics from unavailable measurements and
/// real measured TCP/DNS results.
#[derive(Debug, Clone, PartialEq)]
pub enum NetworkOverviewState {
    /// No diagnostic run has been executed in this session yet.
    NotRun,
    /// A diagnostic run could not obtain measurements.
    Unavailable(String),
    /// Summary of an actual completed DNS/TCP probe run.
    Measured {
        /// Host that was probed.
        host: String,
        /// Port that was probed.
        port: u16,
        /// Whether DNS resolved successfully.
        dns_resolved: bool,
        /// Average TCP handshake RTT in ms if at least one probe succeeded.
        avg_tcp_rtt_ms: Option<f64>,
    },
}

/// State owned by the Dashboard page.
#[derive(Debug, Clone, PartialEq)]
pub struct DashboardState {
    /// Read-only host platform overview.
    pub system: SystemOverview,
    /// Latest asynchronous Roblox discovery status.
    pub roblox: RobloxLoadState,
    /// Latest network diagnostics overview (defaults to `NotRun`).
    pub network: NetworkOverviewState,
}

impl DashboardState {
    /// Constructs the initial dashboard state with honest loading/untested states.
    pub fn from_platform(platform: &dyn Platform) -> Self {
        Self {
            system: SystemOverview::from_platform(platform),
            roblox: RobloxLoadState::Loading,
            network: NetworkOverviewState::NotRun,
        }
    }

    /// Marks the Roblox discovery card as loading before starting a refresh scan.
    pub fn begin_roblox_refresh(&mut self) {
        self.roblox = RobloxLoadState::Loading;
    }

    /// Applies the result of a completed background Roblox discovery scan.
    pub fn apply_roblox_result(&mut self, result: Result<DiscoveryReport, String>) {
        self.roblox = match result {
            Ok(report) => RobloxLoadState::Loaded(RobloxSummary::from_report(&report)),
            Err(err) => RobloxLoadState::Error(err),
        };
    }

    /// Renders the Dashboard view without performing any blocking work.
    pub fn view<'a, M: Clone + 'a>(
        &'a self,
        on_navigate: impl Fn(Page) -> M + Copy + 'a,
        on_refresh_roblox: M,
    ) -> Element<'a, M> {
        let system_card = self.view_system_card();
        let roblox_card = self.view_roblox_card(on_navigate, on_refresh_roblox);
        let network_card = self.view_network_card(on_navigate);
        let quick_links_card = self.view_quick_links_card(on_navigate);

        let top_row = row![system_card, roblox_card]
            .spacing(16)
            .width(Length::Fill)
            .align_y(Alignment::Start);

        let bottom_row = row![network_card, quick_links_card]
            .spacing(16)
            .width(Length::Fill)
            .align_y(Alignment::Start);

        let content = column![
            section_header("Overview", "Live status from ArcticStrap backend modules.",),
            top_row,
            bottom_row,
        ]
        .spacing(16)
        .width(Length::Fill);

        scrollable(content).height(Length::Fill).into()
    }

    fn view_system_card<'a, M: 'a>(&'a self) -> Element<'a, M> {
        let (badge, tone) = if self.system.supported_runtime {
            ("Windows Runtime", StatusTone::Success)
        } else {
            ("Dev Stub", StatusTone::Warning)
        };

        let mut body = column![
            info_row(
                "Backend",
                self.system.platform_name.to_string(),
                theme::TEXT_PRIMARY,
            ),
            info_row(
                "OS / Architecture",
                format!("{} / {}", self.system.os_name, self.system.arch),
                theme::TEXT_PRIMARY,
            ),
            info_row(
                "Windows Version",
                self.system.windows_version_label.clone(),
                if self.system.windows_version_label == "Unavailable" {
                    theme::TEXT_MUTED
                } else {
                    theme::TEXT_PRIMARY
                },
            ),
            info_row("WOW64", self.system.wow64_label.clone(), theme::TEXT_MUTED),
            info_row(
                "Data Directory",
                self.system.data_dir_label.clone(),
                theme::TEXT_MUTED,
            ),
            info_row(
                "Logs Directory",
                self.system.logs_dir_label.clone(),
                theme::TEXT_MUTED,
            ),
        ]
        .spacing(8)
        .width(Length::Fill);

        if let Some(note) = &self.system.version_note {
            body = body.push(text(note).size(12).color(theme::STATUS_WARN));
        }

        status_card("System Overview", badge, tone, body.into())
    }

    fn view_roblox_card<'a, M: Clone + 'a>(
        &'a self,
        on_navigate: impl Fn(Page) -> M + Copy + 'a,
        on_refresh_roblox: M,
    ) -> Element<'a, M> {
        let (badge, tone, mut body) = match &self.roblox {
            RobloxLoadState::Loading => (
                "Scanning...",
                StatusTone::Info,
                column![
                    text("Scanning official Roblox installation roots in the background...")
                        .size(13)
                        .color(theme::TEXT_MUTED),
                ]
                .spacing(8),
            ),
            RobloxLoadState::Error(err) => (
                "Error",
                StatusTone::Error,
                column![
                    text("Failed to inspect Roblox installation roots.")
                        .size(13)
                        .color(theme::STATUS_ERROR),
                    text(err).size(12).color(theme::TEXT_MUTED),
                ]
                .spacing(8),
            ),
            RobloxLoadState::Loaded(summary) if summary.discovered_count == 0 => (
                "Not Found",
                StatusTone::Warning,
                column![
                    info_row(
                        "Status",
                        "No valid Roblox Player installation discovered".to_string(),
                        theme::STATUS_WARN,
                    ),
                    info_row(
                        "Roots Checked",
                        summary.roots_checked.to_string(),
                        theme::TEXT_PRIMARY,
                    ),
                    text(
                        "ArcticStrap never fabricates or replaces the official Roblox Player. \
                         Install Roblox Player or inspect details on the Roblox page.",
                    )
                    .size(12)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(8),
            ),
            RobloxLoadState::Loaded(summary) => {
                let exe_label = if summary.has_executable {
                    "RobloxPlayerBeta.exe present"
                } else {
                    "Executable missing"
                };
                let exe_color = if summary.has_executable {
                    theme::STATUS_OK
                } else {
                    theme::STATUS_WARN
                };

                let mut col = column![
                    info_row(
                        "Versions Found",
                        summary.discovered_count.to_string(),
                        theme::TEXT_PRIMARY,
                    ),
                    info_row(
                        "Latest Version",
                        summary
                            .primary_version
                            .clone()
                            .unwrap_or_else(|| "Unavailable".to_string()),
                        theme::STATUS_OK,
                    ),
                    info_row(
                        "Install Scope",
                        summary
                            .primary_scope
                            .clone()
                            .unwrap_or_else(|| "Unavailable".to_string()),
                        theme::TEXT_PRIMARY,
                    ),
                    info_row("Executable", exe_label.to_string(), exe_color),
                    info_row(
                        "Roots Checked",
                        summary.roots_checked.to_string(),
                        theme::TEXT_MUTED,
                    ),
                ]
                .spacing(8);

                if !summary.warnings.is_empty() {
                    col = col.push(
                        text(format!(
                            "{} discovery warning(s) reported.",
                            summary.warnings.len()
                        ))
                        .size(12)
                        .color(theme::STATUS_WARN),
                    );
                }

                ("Installed", StatusTone::Success, col)
            }
        };

        let refresh_btn = if matches!(self.roblox, RobloxLoadState::Loading) {
            disabled_button("Refreshing...")
        } else {
            action_button("Refresh Scan", on_refresh_roblox)
        };

        let actions = row![
            refresh_btn,
            action_button("Open Roblox", on_navigate(Page::Roblox)),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        body = body.push(actions).width(Length::Fill);

        status_card("Roblox Player", badge, tone, body.into())
    }

    fn view_network_card<'a, M: Clone + 'a>(
        &'a self,
        on_navigate: impl Fn(Page) -> M + Copy + 'a,
    ) -> Element<'a, M> {
        let (badge, tone, mut body) = match &self.network {
            NetworkOverviewState::NotRun => (
                "Not Run",
                StatusTone::Warning,
                column![
                    info_row(
                        "Diagnostics",
                        "No test run in this session".to_string(),
                        theme::TEXT_PRIMARY
                    ),
                    info_row(
                        "ICMP Packet Loss",
                        "Unavailable (requires elevated APIs)".to_string(),
                        theme::TEXT_MUTED
                    ),
                    text(
                        "Run independent DNS and TCP handshake checks on the Network page. \
                         Generic DNS/TCP probes do not measure proprietary in-game Roblox latency.",
                    )
                    .size(12)
                    .color(theme::TEXT_MUTED),
                ]
                .spacing(8),
            ),
            NetworkOverviewState::Unavailable(reason) => (
                "Unavailable",
                StatusTone::Muted,
                column![
                    info_row(
                        "Status",
                        "Measurement unavailable".to_string(),
                        theme::STATUS_WARN
                    ),
                    text(reason).size(12).color(theme::TEXT_MUTED),
                ]
                .spacing(8),
            ),
            NetworkOverviewState::Measured {
                host,
                port,
                dns_resolved,
                avg_tcp_rtt_ms,
            } => {
                let rtt_label = avg_tcp_rtt_ms
                    .map(|ms| format!("{ms:.1} ms (TCP handshake)"))
                    .unwrap_or_else(|| "Unavailable".to_string());
                (
                    "Measured",
                    StatusTone::Info,
                    column![
                        info_row("Endpoint", format!("{host}:{port}"), theme::TEXT_PRIMARY),
                        info_row(
                            "DNS Resolution",
                            if *dns_resolved { "Resolved" } else { "Failed" }.to_string(),
                            if *dns_resolved {
                                theme::STATUS_OK
                            } else {
                                theme::STATUS_ERROR
                            },
                        ),
                        info_row("Avg TCP RTT", rtt_label, theme::TEXT_PRIMARY),
                        text(
                            "TCP handshake RTT does not represent Roblox in-game replication latency.",
                        )
                        .size(12)
                        .color(theme::TEXT_MUTED),
                    ]
                    .spacing(8),
                )
            }
        };

        body = body
            .push(action_button("Open Network", on_navigate(Page::Network)))
            .width(Length::Fill);

        status_card("Network Diagnostics", badge, tone, body.into())
    }

    fn view_quick_links_card<'a, M: Clone + 'a>(
        &'a self,
        on_navigate: impl Fn(Page) -> M + Copy + 'a,
    ) -> Element<'a, M> {
        let body = column![
            info_row(
                "Settings & Profiles",
                "Validated persistent configuration and named profiles".to_string(),
                theme::TEXT_PRIMARY,
            ),
            info_row(
                "Updates",
                "Verification ready; no live release feed configured yet".to_string(),
                theme::TEXT_MUTED,
            ),
            info_row(
                "Logs",
                "Rotating file logger with bounded sanitized log viewer".to_string(),
                theme::TEXT_PRIMARY,
            ),
            row![
                action_button("Settings", on_navigate(Page::Settings)),
                action_button("Updates", on_navigate(Page::Updates)),
                action_button("Logs", on_navigate(Page::Logs)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(10)
        .width(Length::Fill);

        status_card("Workspace Pages", "Ready", StatusTone::Success, body.into())
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use arctic_platform::{OsInfo, RobloxInstallRoot};
    use arctic_roblox::{InstalledVersion, RobloxVersion};

    use super::*;

    struct MockPlatform;

    impl Platform for MockPlatform {
        fn name(&self) -> &'static str {
            "mock-windows"
        }

        fn is_supported_runtime(&self) -> bool {
            true
        }

        fn os_info(&self) -> OsInfo {
            OsInfo {
                os_name: "windows".to_string(),
                arch: "x86_64".to_string(),
                is_wow64: Some(false),
                windows_version: None,
                version_note: Some("unavailable in mock".to_string()),
            }
        }

        fn data_dir(&self) -> arctic_core::Result<PathBuf> {
            Ok(PathBuf::from("C:\\ArcticStrap"))
        }

        fn roblox_install_dir(&self) -> arctic_core::Result<PathBuf> {
            Ok(PathBuf::from("C:\\Roblox\\Versions"))
        }

        fn roblox_install_roots(&self) -> arctic_core::Result<Vec<RobloxInstallRoot>> {
            Ok(vec![])
        }

        fn roblox_basic_settings_path(&self) -> arctic_core::Result<PathBuf> {
            Ok(PathBuf::from("C:\\Roblox\\GlobalBasicSettings_13.xml"))
        }
    }

    #[test]
    fn initial_state_is_honest_loading_and_untested() {
        let state = DashboardState::from_platform(&MockPlatform);
        assert_eq!(state.roblox, RobloxLoadState::Loading);
        assert_eq!(state.network, NetworkOverviewState::NotRun);
        assert_eq!(state.system.windows_version_label, "Unavailable");
        assert!(state.system.supported_runtime);
    }

    #[test]
    fn applies_empty_discovery_report() {
        let mut state = DashboardState::from_platform(&MockPlatform);
        let report = DiscoveryReport {
            roots_checked: vec![],
            installations: vec![],
            warnings: vec![],
        };
        state.apply_roblox_result(Ok(report));
        assert_eq!(
            state.roblox,
            RobloxLoadState::Loaded(RobloxSummary {
                discovered_count: 0,
                roots_checked: 0,
                primary_version: None,
                primary_scope: None,
                has_executable: false,
                warnings: vec![],
            })
        );
    }

    #[test]
    fn summarizes_installed_version_and_scope() {
        let version = RobloxVersion::parse("version-0123456789abcdef").unwrap();
        let report = DiscoveryReport {
            roots_checked: vec![RobloxInstallRoot {
                scope: InstallScope::PerUser,
                versions_dir: PathBuf::from("C:\\Roblox\\Versions"),
                user_writable: true,
            }],
            installations: vec![InstalledVersion {
                version,
                scope: InstallScope::PerUser,
                user_writable: true,
                install_dir: PathBuf::from("C:\\Roblox\\Versions\\version-0123456789abcdef"),
                executable_path: Some(PathBuf::from(
                    "C:\\Roblox\\Versions\\version-0123456789abcdef\\RobloxPlayerBeta.exe",
                )),
            }],
            warnings: vec!["skipped invalid dir".to_string()],
        };
        let summary = RobloxSummary::from_report(&report);
        assert_eq!(summary.discovered_count, 1);
        assert_eq!(
            summary.primary_version.as_deref(),
            Some("version-0123456789abcdef")
        );
        assert_eq!(summary.primary_scope.as_deref(), Some("Per-user"));
        assert!(summary.has_executable);
        assert_eq!(summary.warnings.len(), 1);
    }

    #[test]
    fn applies_discovery_error_state() {
        let mut state = DashboardState::from_platform(&MockPlatform);
        state.apply_roblox_result(Err("permission denied".to_string()));
        assert_eq!(
            state.roblox,
            RobloxLoadState::Error("permission denied".to_string())
        );
    }
}
