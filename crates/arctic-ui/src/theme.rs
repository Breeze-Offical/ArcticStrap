//! ArcticStrap Iced color palette and accessible widget styling helpers (Iced 0.13).
//!
//! Foreground colors are chosen for WCAG AA+ readability against `BG_SURFACE`
//! (`#161D28`) and `BG_BASE` (`#0F141C`).

use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Theme};

/// Deep slate background behind the main workspace area.
pub const BG_BASE: Color = Color::from_rgb8(15, 20, 28);
/// Slightly elevated surface for sidebar and cards.
pub const BG_SURFACE: Color = Color::from_rgb8(22, 29, 40);
/// Subtle hover/active surface highlight.
pub const BG_ELEVATED: Color = Color::from_rgb8(31, 41, 56);
/// Hairline border and divider tone.
pub const BORDER_SUBTLE: Color = Color::from_rgb8(45, 58, 76);
/// Primary arctic cyan accent color.
pub const ACCENT: Color = Color::from_rgb8(96, 196, 244);
/// Darker cyan press fill for primary buttons.
pub const ACCENT_DIM: Color = Color::from_rgb8(56, 146, 196);
/// High-contrast dark ink on bright accent surfaces.
pub const INK_ON_ACCENT: Color = Color::from_rgb8(10, 16, 24);
/// Primary readable text color.
pub const TEXT_PRIMARY: Color = Color::from_rgb8(232, 238, 245);
/// Secondary/muted descriptive text color (AA+ on `BG_SURFACE`).
pub const TEXT_MUTED: Color = Color::from_rgb8(148, 163, 184);
/// Healthy / detected status tint.
pub const STATUS_OK: Color = Color::from_rgb8(74, 222, 128);
/// Warning / development-stub / untested tint.
pub const STATUS_WARN: Color = Color::from_rgb8(245, 184, 76);
/// Error / failed / destructive status tint.
pub const STATUS_ERROR: Color = Color::from_rgb8(248, 113, 113);
/// Soft selection highlight inside text inputs.
pub const SELECTION_BG: Color = Color::from_rgb8(38, 86, 118);

/// Root window container style.
pub fn root_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_BASE)),
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

/// Sidebar navigation surface style.
pub fn sidebar_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SURFACE)),
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

/// Bordered content card style.
pub fn card_container(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SURFACE)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 8.0.into(),
        },
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

/// Inset panel style for code/log/XML previews and confirmation banners.
pub fn inset_container(border_color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(BG_BASE)),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 6.0.into(),
        },
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

/// Subtle bordered status badge container style.
pub fn badge_container(tint: Color) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| container::Style {
        background: Some(Background::Color(BG_ELEVATED)),
        border: Border {
            color: tint,
            width: 1.0,
            radius: 999.0.into(),
        },
        text_color: Some(tint),
        ..Default::default()
    }
}

/// Navigation button style distinguishing the active route and hover states.
pub fn nav_button(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme: &Theme, status: button::Status| {
        let background = if active {
            BG_ELEVATED
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => BG_ELEVATED,
                button::Status::Active | button::Status::Disabled => Color::TRANSPARENT,
            }
        };

        let border_color = match (active, status) {
            (true, _) => ACCENT,
            (false, button::Status::Hovered | button::Status::Pressed) => BORDER_SUBTLE,
            (false, button::Status::Active | button::Status::Disabled) => Color::TRANSPARENT,
        };

        let text_color = match (active, status) {
            (true, _) | (false, button::Status::Hovered | button::Status::Pressed) => TEXT_PRIMARY,
            (false, button::Status::Active | button::Status::Disabled) => TEXT_MUTED,
        };

        button::Style {
            background: Some(Background::Color(background)),
            text_color,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    }
}

/// Secondary action button style for card links and refresh controls.
pub fn action_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (background, border_color, text_color) = match status {
        button::Status::Active => (BG_ELEVATED, BORDER_SUBTLE, TEXT_PRIMARY),
        button::Status::Hovered => (BG_ELEVATED, ACCENT, TEXT_PRIMARY),
        button::Status::Pressed => (BG_SURFACE, ACCENT, ACCENT),
        button::Status::Disabled => (BG_SURFACE, BORDER_SUBTLE, TEXT_MUTED),
    };

    button::Style {
        background: Some(Background::Color(background)),
        text_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

/// Primary accent button style for main actions.
pub fn primary_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (background, border_color, text_color) = match status {
        button::Status::Active => (ACCENT, ACCENT, INK_ON_ACCENT),
        button::Status::Hovered => (Color::from_rgb8(125, 211, 252), ACCENT, INK_ON_ACCENT),
        button::Status::Pressed => (ACCENT_DIM, ACCENT, TEXT_PRIMARY),
        button::Status::Disabled => (BG_ELEVATED, BORDER_SUBTLE, TEXT_MUTED),
    };

    button::Style {
        background: Some(Background::Color(background)),
        text_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

/// Destructive button style for confirmed delete/restore/reset actions.
pub fn danger_button(_theme: &Theme, status: button::Status) -> button::Style {
    let (background, border_color, text_color) = match status {
        button::Status::Active => (BG_ELEVATED, STATUS_ERROR, STATUS_ERROR),
        button::Status::Hovered => (STATUS_ERROR, STATUS_ERROR, INK_ON_ACCENT),
        button::Status::Pressed => (Color::from_rgb8(220, 38, 38), STATUS_ERROR, TEXT_PRIMARY),
        button::Status::Disabled => (BG_SURFACE, BORDER_SUBTLE, TEXT_MUTED),
    };

    button::Style {
        background: Some(Background::Color(background)),
        text_color,
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

/// Accessible dark text input style with explicit focus ring.
pub fn input_style(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused => ACCENT,
        text_input::Status::Hovered => TEXT_MUTED,
        text_input::Status::Active | text_input::Status::Disabled => BORDER_SUBTLE,
    };

    text_input::Style {
        background: Background::Color(BG_BASE),
        border: Border {
            color: border_color,
            width: 1.0,
            radius: 6.0.into(),
        },
        icon: TEXT_MUTED,
        placeholder: TEXT_MUTED,
        value: TEXT_PRIMARY,
        selection: SELECTION_BG,
    }
}
