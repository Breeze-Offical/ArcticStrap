//! Logs page (Stage 2.4.3).
//!
//! Displays a bounded, control-character-sanitized tail of the rotating log
//! file read asynchronously via `arctic_core::read_log_tail`.

use arctic_core::LogSnapshot;
use iced::widget::{column, container, row, scrollable, text};
use iced::{Alignment, Element, Length};

use crate::components::{
    StatusTone, action_button, disabled_button, feedback_banner, info_row, section_header,
    status_card,
};
use crate::theme;

/// Messages scoped to the Logs page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogsMsg {
    /// Reload the trailing log lines asynchronously from disk.
    Refresh,
}

/// Async loading state for the log viewer page.
#[derive(Debug, Clone)]
pub struct LogsPageState {
    /// Whether a background log read is running.
    pub loading: bool,
    /// Latest bounded log snapshot, if loaded.
    pub snapshot: Option<LogSnapshot>,
    /// Last missing-file or read error message, if any.
    pub error: Option<String>,
}

impl Default for LogsPageState {
    fn default() -> Self {
        Self {
            loading: false,
            snapshot: None,
            error: None,
        }
    }
}

impl LogsPageState {
    /// Marks a log reload as in progress.
    pub fn begin_load(&mut self) {
        self.loading = true;
        self.error = None;
    }

    /// Applies the result of a background log-tail read.
    pub fn apply_result(&mut self, result: Result<LogSnapshot, String>) {
        self.loading = false;
        match result {
            Ok(snapshot) => {
                self.snapshot = Some(snapshot);
                self.error = None;
            }
            Err(err) => {
                self.snapshot = None;
                self.error = Some(err);
            }
        }
    }

    /// Renders the Stage 2.4.3 Logs viewer page.
    pub fn view<'a, M: Clone + 'a>(
        &'a self,
        wrap: impl Fn(LogsMsg) -> M + Copy + 'a,
    ) -> Element<'a, M> {
        let refresh_btn = if self.loading {
            disabled_button("Refreshing...")
        } else {
            action_button("Refresh Logs", wrap(LogsMsg::Refresh))
        };

        let mut root = column![
            row![
                container(section_header(
                    "Application Logs",
                    "Bounded, sanitized tail of ArcticStrap's rotating log file.",
                ))
                .width(Length::Fill),
                refresh_btn,
            ]
            .spacing(12)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        ]
        .spacing(16)
        .width(Length::Fill);

        if let Some(err) = &self.error {
            root = root.push(feedback_banner(err, StatusTone::Warning));
        }

        match &self.snapshot {
            Some(snap) => {
                let mut meta = column![
                    info_row(
                        "Log File",
                        snap.path.display().to_string(),
                        theme::TEXT_PRIMARY
                    ),
                    info_row(
                        "Total Size",
                        format!("{} bytes", snap.total_bytes),
                        theme::TEXT_MUTED
                    ),
                    info_row(
                        "Displayed Lines",
                        if snap.truncated {
                            format!("{} (truncated to trailing 128 KiB)", snap.lines.len())
                        } else {
                            snap.lines.len().to_string()
                        },
                        theme::TEXT_MUTED,
                    ),
                ]
                .spacing(6);

                let content_text = if snap.lines.is_empty() {
                    "Log file is currently empty.".to_string()
                } else {
                    snap.lines.join("\n")
                };

                meta = meta.push(
                    container(text(content_text).size(12).color(theme::TEXT_PRIMARY))
                        .width(Length::Fill)
                        .padding(12)
                        .style(theme::inset_container(theme::BORDER_SUBTLE)),
                );

                root = root.push(status_card(
                    "Log Output",
                    if snap.truncated {
                        "Truncated"
                    } else {
                        "Loaded"
                    },
                    if snap.truncated {
                        StatusTone::Warning
                    } else {
                        StatusTone::Success
                    },
                    meta.into(),
                ));
            }
            None if self.loading => {
                root = root.push(status_card(
                    "Log Output",
                    "Loading...",
                    StatusTone::Info,
                    text("Reading rotating log file in the background...")
                        .size(13)
                        .color(theme::TEXT_MUTED)
                        .into(),
                ));
            }
            None => {
                root = root.push(status_card(
                    "Log Output",
                    "No Log Data",
                    StatusTone::Muted,
                    text("No log file snapshot loaded yet. Click Refresh Logs once file logging is active.")
                        .size(13)
                        .color(theme::TEXT_MUTED)
                        .into(),
                ));
            }
        }

        scrollable(root).height(Length::Fill).into()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn tracks_missing_log_error_and_loaded_snapshot() {
        let mut state = LogsPageState::default();
        state.begin_load();
        assert!(state.loading);

        state.apply_result(Err("log file not found".to_string()));
        assert!(!state.loading);
        assert!(state.snapshot.is_none());
        assert_eq!(state.error.as_deref(), Some("log file not found"));

        state.apply_result(Ok(LogSnapshot {
            path: PathBuf::from("/tmp/arcticstrap.log"),
            truncated: false,
            total_bytes: 20,
            lines: vec!["[INFO] started".to_string()],
        }));
        assert!(state.error.is_none());
        assert_eq!(state.snapshot.unwrap().lines.len(), 1);
    }
}
