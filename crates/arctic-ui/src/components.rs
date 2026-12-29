//! Reusable, theme-consistent UI components for ArcticStrap views.

use iced::widget::{button, column, container, row, text};
use iced::{Alignment, Color, Element, Length};

use crate::theme;

/// Semantic tone used for status badges and summary values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusTone {
    /// Neutral informational state.
    Info,
    /// Healthy / discovered state.
    Success,
    /// Warning, stub runtime, or not-yet-measured state.
    Warning,
    /// Error / failed discovery state.
    Error,
    /// Muted / unavailable metadata state.
    Muted,
}

impl StatusTone {
    /// Returns the high-contrast foreground color associated with this tone.
    pub const fn color(self) -> Color {
        match self {
            Self::Info => theme::ACCENT,
            Self::Success => theme::STATUS_OK,
            Self::Warning => theme::STATUS_WARN,
            Self::Error => theme::STATUS_ERROR,
            Self::Muted => theme::TEXT_MUTED,
        }
    }
}

/// Renders a consistent section heading with short subtitle.
pub fn section_header<'a, M: 'a>(title: &'a str, subtitle: &'a str) -> Element<'a, M> {
    column![
        text(title).size(16).color(theme::TEXT_PRIMARY),
        text(subtitle).size(12).color(theme::TEXT_MUTED),
    ]
    .spacing(2)
    .into()
}

/// Renders a compact bordered status pill badge.
pub fn status_badge<'a, M: 'a>(label: &'a str, tone: StatusTone) -> Element<'a, M> {
    container(text(label).size(12).color(tone.color()))
        .padding([3, 10])
        .style(theme::badge_container(tone.color()))
        .into()
}

/// Renders a two-column key/value information row.
pub fn info_row<'a, M: 'a>(label: &'a str, value: String, value_color: Color) -> Element<'a, M> {
    row![
        text(label)
            .size(13)
            .color(theme::TEXT_MUTED)
            .width(Length::FillPortion(2)),
        text(value)
            .size(13)
            .color(value_color)
            .width(Length::FillPortion(3)),
    ]
    .spacing(12)
    .align_y(Alignment::Start)
    .width(Length::Fill)
    .into()
}

/// Renders a bordered surface card with title, status badge, and caller-provided body.
pub fn status_card<'a, M: 'a>(
    title: &'a str,
    badge_label: &'a str,
    tone: StatusTone,
    body: Element<'a, M>,
) -> Element<'a, M> {
    let header = row![
        text(title)
            .size(16)
            .color(theme::TEXT_PRIMARY)
            .width(Length::Fill),
        status_badge(badge_label, tone),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    container(column![header, body].spacing(12).width(Length::Fill))
        .width(Length::Fill)
        .padding(18)
        .style(theme::card_container)
        .into()
}

/// Renders a secondary bordered action button with consistent padding and hover feedback.
pub fn action_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).size(13))
        .padding([7, 14])
        .style(theme::action_button)
        .on_press(on_press)
        .into()
}

/// Renders a primary accent action button.
pub fn primary_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).size(13))
        .padding([7, 14])
        .style(theme::primary_button)
        .on_press(on_press)
        .into()
}

/// Renders a destructive action button (used inside explicit confirmations).
pub fn danger_button<'a, M: Clone + 'a>(label: &'a str, on_press: M) -> Element<'a, M> {
    button(text(label).size(13))
        .padding([7, 14])
        .style(theme::danger_button)
        .on_press(on_press)
        .into()
}

/// Renders a disabled secondary button when an action is currently running.
pub fn disabled_button<'a, M: 'a>(label: &'a str) -> Element<'a, M> {
    button(text(label).size(13))
        .padding([7, 14])
        .style(theme::action_button)
        .into()
}

/// Renders an inline feedback banner for errors, warnings, or confirmations.
pub fn feedback_banner<'a, M: 'a>(message: &'a str, tone: StatusTone) -> Element<'a, M> {
    container(text(message).size(13).color(tone.color()))
        .width(Length::Fill)
        .padding([10, 14])
        .style(theme::inset_container(tone.color()))
        .into()
}
