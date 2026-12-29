//! Network diagnostics page (Stage 2.3).
//!
//! Runs independent DNS resolution and TCP handshake probes via `arctic-net`.
//! Never claims generic TCP/DNS measurements represent proprietary Roblox
//! in-game replication latency.

use arctic_core::DiagnosticsSettings;
use arctic_net::{DiagnosticReport, DiagnosticsConfig, PacketLossStatus};
use iced::widget::{column, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::components::{
    StatusTone, disabled_button, feedback_banner, info_row, primary_button, section_header,
    status_card,
};
use crate::pages::dashboard::NetworkOverviewState;
use crate::theme;

/// Messages scoped to the Network diagnostics page.
#[derive(Debug, Clone)]
pub enum NetworkMsg {
    /// Update host input field.
    HostChanged(String),
    /// Update port input field.
    PortChanged(String),
    /// Update sample count input field.
    SamplesChanged(String),
    /// Validate inputs and launch an asynchronous diagnostic run.
    RunDiagnostics,
}

/// Lifecycle state of the network diagnostics page.
#[derive(Debug, Clone)]
pub struct NetworkPageState {
    /// Editable host input.
    pub host_input: String,
    /// Editable TCP port input.
    pub port_input: String,
    /// Editable sample count input.
    pub samples_input: String,
    /// Per-attempt timeout (ms) carried from config.
    pub timeout_ms: u64,
    /// Whether a diagnostic probe is currently executing off the UI thread.
    pub running: bool,
    /// Last completed diagnostic report, if any.
    pub report: Option<DiagnosticReport>,
    /// Last validation or runtime error message, if any.
    pub error: Option<String>,
}

impl NetworkPageState {
    /// Initializes inputs from persisted [`DiagnosticsSettings`].
    pub fn from_settings(settings: &DiagnosticsSettings) -> Self {
        Self {
            host_input: settings.default_host.clone(),
            port_input: settings.default_port.to_string(),
            samples_input: settings.default_samples.to_string(),
            timeout_ms: settings.default_timeout_ms,
            running: false,
            report: None,
            error: None,
        }
    }

    /// Parses and validates current inputs into a [`DiagnosticsConfig`].
    pub fn build_config(&self) -> Result<DiagnosticsConfig, String> {
        let port = self
            .port_input
            .trim()
            .parse::<u16>()
            .map_err(|_| "Port must be a valid integer (1..=65535).".to_string())?;
        let samples = self
            .samples_input
            .trim()
            .parse::<u32>()
            .map_err(|_| "Samples must be a valid integer (1..=20).".to_string())?;

        let cfg = DiagnosticsConfig {
            host: self.host_input.trim().to_string(),
            port,
            samples,
            timeout_ms: self.timeout_ms,
            interval_ms: 100,
        };
        cfg.validate().map_err(|e| e.to_string())?;
        Ok(cfg)
    }

    /// Marks diagnostics as running.
    pub fn begin_run(&mut self) {
        self.running = true;
        self.error = None;
    }

    /// Applies the outcome of an async diagnostic run and returns a dashboard summary.
    pub fn apply_result(
        &mut self,
        result: Result<DiagnosticReport, String>,
    ) -> NetworkOverviewState {
        self.running = false;
        match result {
            Ok(report) => {
                let overview = NetworkOverviewState::Measured {
                    host: report.host.clone(),
                    port: report.port,
                    dns_resolved: report.dns.resolved,
                    avg_tcp_rtt_ms: report
                        .tcp_probe
                        .as_ref()
                        .and_then(|p| p.stats.as_ref().map(|s| s.avg_ms)),
                };
                self.report = Some(report);
                self.error = None;
                overview
            }
            Err(err) => {
                self.error = Some(err.clone());
                NetworkOverviewState::Unavailable(err)
            }
        }
    }

    /// Renders the Stage 2.3 Network diagnostics page.
    pub fn view<'a, M: Clone + 'a>(
        &'a self,
        wrap: impl Fn(NetworkMsg) -> M + Copy + 'a,
    ) -> Element<'a, M> {
        let mut root = column![
            section_header(
                "Network Diagnostics",
                "Independent DNS resolution and TCP handshake reachability probes.",
            ),
            feedback_banner(
                "Scope notice: DNS and TCP handshake timings measure basic endpoint reachability \
                 only. They do NOT measure proprietary Roblox in-game replication or game-server latency.",
                StatusTone::Warning,
            ),
            self.view_controls_card(wrap),
        ]
        .spacing(16)
        .width(Length::Fill);

        if let Some(err) = &self.error {
            root = root.push(feedback_banner(err, StatusTone::Error));
        }

        match &self.report {
            None => {
                let msg = if self.running {
                    "Running DNS resolution and TCP handshake probes in the background..."
                } else {
                    "No diagnostic run has been executed in this session yet. Choose a host and click Run Diagnostics."
                };
                let badge = if self.running {
                    "Running..."
                } else {
                    "Not Run"
                };
                let tone = if self.running {
                    StatusTone::Info
                } else {
                    StatusTone::Warning
                };
                root = root.push(status_card(
                    "Diagnostic Results",
                    badge,
                    tone,
                    text(msg).size(13).color(theme::TEXT_MUTED).into(),
                ));
            }
            Some(report) => {
                let pair = row![self.view_dns_card(report), self.view_stats_card(report)]
                    .spacing(16)
                    .width(Length::Fill)
                    .align_y(Alignment::Start);

                root = root.push(pair).push(self.view_tcp_card(report));
            }
        }

        scrollable(root).height(Length::Fill).into()
    }

    fn view_controls_card<'a, M: Clone + 'a>(
        &'a self,
        wrap: impl Fn(NetworkMsg) -> M + Copy + 'a,
    ) -> Element<'a, M> {
        let run_btn = if self.running {
            disabled_button("Running...")
        } else if self.report.is_some() {
            primary_button("Re-run Diagnostics", wrap(NetworkMsg::RunDiagnostics))
        } else {
            primary_button("Run Diagnostics", wrap(NetworkMsg::RunDiagnostics))
        };

        let controls = row![
            text_input("Hostname (e.g. www.roblox.com)", &self.host_input)
                .on_input(move |v| wrap(NetworkMsg::HostChanged(v)))
                .padding(8)
                .size(13)
                .style(theme::input_style)
                .width(Length::FillPortion(3)),
            text_input("Port", &self.port_input)
                .on_input(move |v| wrap(NetworkMsg::PortChanged(v)))
                .padding(8)
                .size(13)
                .style(theme::input_style)
                .width(Length::FillPortion(1)),
            text_input("Samples", &self.samples_input)
                .on_input(move |v| wrap(NetworkMsg::SamplesChanged(v)))
                .padding(8)
                .size(13)
                .style(theme::input_style)
                .width(Length::FillPortion(1)),
            run_btn,
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let badge = if self.running { "Probing" } else { "Ready" };
        let tone = if self.running {
            StatusTone::Info
        } else {
            StatusTone::Muted
        };

        status_card("Probe Target", badge, tone, controls.into())
    }

    fn view_dns_card<'a, M: 'a>(&'a self, report: &'a DiagnosticReport) -> Element<'a, M> {
        let (badge, tone) = if report.dns.resolved {
            ("Resolved", StatusTone::Success)
        } else {
            ("Failed", StatusTone::Error)
        };

        let mut body = column![
            info_row(
                "Endpoint",
                format!("{}:{}", report.host, report.port),
                theme::TEXT_PRIMARY,
            ),
            info_row(
                "DNS Lookup Time",
                format!("{:.2} ms (not in-game latency)", report.dns.duration_ms),
                theme::TEXT_MUTED,
            ),
            info_row(
                "Addresses",
                if report.dns.addresses.is_empty() {
                    "None".to_string()
                } else {
                    report.dns.addresses.join(", ")
                },
                theme::TEXT_PRIMARY,
            ),
        ]
        .spacing(8)
        .width(Length::Fill);

        if let Some(err) = &report.dns.error {
            body = body.push(text(err).size(12).color(theme::STATUS_ERROR));
        }

        status_card("DNS Resolution", badge, tone, body.into())
    }

    fn view_stats_card<'a, M: 'a>(&'a self, report: &'a DiagnosticReport) -> Element<'a, M> {
        let mut body = column![].spacing(8).width(Length::Fill);

        let (badge, tone) =
            match report.tcp_probe.as_ref().and_then(|p| p.stats.as_ref()) {
                Some(stats) => {
                    body = body
                        .push(info_row(
                            "Min RTT (TCP)",
                            format!("{:.2} ms", stats.min_ms),
                            theme::TEXT_PRIMARY,
                        ))
                        .push(info_row(
                            "Avg RTT (TCP)",
                            format!("{:.2} ms", stats.avg_ms),
                            theme::ACCENT,
                        ))
                        .push(info_row(
                            "Max RTT (TCP)",
                            format!("{:.2} ms", stats.max_ms),
                            theme::TEXT_PRIMARY,
                        ))
                        .push(info_row(
                            "Jitter",
                            stats
                                .jitter_ms
                                .map(|j| format!("{j:.2} ms"))
                                .unwrap_or_else(|| "Unavailable (< 2 samples)".to_string()),
                            theme::TEXT_PRIMARY,
                        ));
                    ("Measured", StatusTone::Info)
                }
                None => {
                    body = body.push(
                    text("No successful TCP handshake samples available to compute latency/jitter.")
                        .size(13)
                        .color(theme::TEXT_MUTED),
                );
                    ("Unavailable", StatusTone::Warning)
                }
            };

        let icmp_text = match &report.icmp_packet_loss {
            PacketLossStatus::Measured {
                sent,
                failed,
                failure_pct,
            } => format!("{failure_pct:.1}% ({failed}/{sent})"),
            PacketLossStatus::Unavailable { reason } => format!("Unavailable: {reason}"),
        };
        body = body.push(info_row("ICMP Packet Loss", icmp_text, theme::TEXT_MUTED));

        status_card("Latency & Loss Statistics", badge, tone, body.into())
    }

    fn view_tcp_card<'a, M: 'a>(&'a self, report: &'a DiagnosticReport) -> Element<'a, M> {
        let Some(probe) = &report.tcp_probe else {
            return status_card(
                "TCP Handshake Probe",
                "Skipped",
                StatusTone::Warning,
                text("TCP probe skipped because DNS resolution returned no addresses.")
                    .size(13)
                    .color(theme::TEXT_MUTED)
                    .into(),
            );
        };

        let loss_label = match &probe.tcp_failure_rate {
            PacketLossStatus::Measured {
                sent,
                failed,
                failure_pct,
            } => format!("{failure_pct:.1}% failed ({failed}/{sent} attempts)"),
            PacketLossStatus::Unavailable { reason } => format!("Unavailable ({reason})"),
        };

        let samples_text = if probe.rtt_samples_ms.is_empty() {
            "None succeeded".to_string()
        } else {
            probe
                .rtt_samples_ms
                .iter()
                .map(|ms| format!("{ms:.2} ms"))
                .collect::<Vec<_>>()
                .join(", ")
        };

        let mut body = column![
            info_row(
                "Tested Address",
                probe.target_addr.clone(),
                theme::TEXT_PRIMARY
            ),
            info_row("TCP Failure Rate", loss_label, theme::TEXT_PRIMARY),
            info_row("RTT Samples", samples_text, theme::TEXT_MUTED),
            info_row("Scope", report.scope_note.clone(), theme::TEXT_MUTED),
        ]
        .spacing(8)
        .width(Length::Fill);

        for err in &probe.errors {
            body = body.push(text(err).size(12).color(theme::STATUS_ERROR));
        }

        let (badge, tone) = if probe.rtt_samples_ms.is_empty() {
            ("Failed", StatusTone::Error)
        } else if probe.errors.is_empty() {
            ("Reachable", StatusTone::Success)
        } else {
            ("Partial", StatusTone::Warning)
        };

        status_card("TCP Handshake Probe", badge, tone, body.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_probe_inputs() {
        let mut state = NetworkPageState::from_settings(&DiagnosticsSettings::default());
        assert!(state.build_config().is_ok());

        state.port_input = "0".to_string();
        assert!(state.build_config().is_err());

        state.port_input = "443".to_string();
        state.samples_input = "99".to_string();
        assert!(state.build_config().is_err());
    }

    #[test]
    fn maps_error_to_unavailable_overview() {
        let mut state = NetworkPageState::from_settings(&DiagnosticsSettings::default());
        state.begin_run();
        let overview = state.apply_result(Err("dns failed".to_string()));
        assert!(!state.running);
        assert_eq!(
            overview,
            NetworkOverviewState::Unavailable("dns failed".to_string())
        );
    }
}
