//! Updates page (Stage 2.4.2).
//!
//! Displays installed version, policy settings, and honest verification
//! readiness from `arctic-updater`. Never invents a production release feed,
//! pinned public key, or unverified download action.

use arctic_core::UpdateSettings;
use arctic_updater::UpdateStatus;
use iced::widget::{column, scrollable, text};
use iced::{Element, Length};

use crate::components::{StatusTone, feedback_banner, info_row, section_header, status_card};
use crate::theme;

/// Renders the Stage 2.4.2 Updates status and policy page.
pub fn view_updates<'a, M: 'a>(
    status: &'a UpdateStatus,
    policy: &'a UpdateSettings,
) -> Element<'a, M> {
    let channel = if policy.allow_prerelease {
        "Prerelease allowed"
    } else {
        "Stable releases only"
    };

    let hosts = if policy.allowed_hosts.is_empty() {
        "None configured".to_string()
    } else {
        policy.allowed_hosts.join(", ")
    };

    let status_body = column![
        info_row(
            "Installed Version",
            status.current_version.clone(),
            theme::TEXT_PRIMARY,
        ),
        info_row(
            "Latest Verified Release",
            status
                .latest_version
                .clone()
                .unwrap_or_else(|| "Unavailable (no feed configured)".to_string()),
            theme::TEXT_MUTED,
        ),
        info_row(
            "Feed Configured",
            if status.feed_configured { "Yes" } else { "No" }.to_string(),
            if status.feed_configured {
                theme::STATUS_OK
            } else {
                theme::STATUS_WARN
            },
        ),
        text(&status.note).size(12).color(theme::TEXT_MUTED),
    ]
    .spacing(8)
    .width(Length::Fill);

    let policy_body = column![
        info_row(
            "Target Platform",
            "x86_64-pc-windows-msvc".to_string(),
            theme::TEXT_PRIMARY
        ),
        info_row("Update Channel", channel.to_string(), theme::TEXT_PRIMARY),
        info_row(
            "Startup Check Policy",
            if policy.check_on_startup {
                "Enabled (idle until feed configured)"
            } else {
                "Disabled"
            }
            .to_string(),
            theme::TEXT_MUTED,
        ),
        info_row("Allowed HTTPS Hosts", hosts, theme::TEXT_MUTED),
        info_row(
            "Anti-Downgrade",
            "Enforced (SemVer 2.0.0)".to_string(),
            theme::STATUS_OK
        ),
    ]
    .spacing(8)
    .width(Length::Fill);

    let security_body = column![
        info_row(
            "Manifest Signature Engine",
            "Ed25519 (verify_strict before JSON parse)".to_string(),
            theme::STATUS_OK,
        ),
        info_row(
            "Artifact Digest Engine",
            "SHA-256 (constant-time equality)".to_string(),
            theme::STATUS_OK,
        ),
        info_row(
            "Pinned Release Key",
            "Not configured (intentional in current stage)".to_string(),
            theme::STATUS_WARN,
        ),
        info_row(
            "Live HTTPS Transport",
            "Not implemented (no unverified downloads allowed)".to_string(),
            theme::STATUS_WARN,
        ),
        info_row(
            "Automatic Binary Replacement",
            "Disabled (handoff plan + rollback ready)".to_string(),
            theme::TEXT_MUTED,
        ),
    ]
    .spacing(8)
    .width(Length::Fill);

    let root = column![
        section_header(
            "Updates",
            "Signed update verification architecture and current availability.",
        ),
        feedback_banner(
            "No production update server, pinned signing key, or live HTTP transport is configured. \
             ArcticStrap will never download, execute, or install unverified artifacts.",
            StatusTone::Warning,
        ),
        status_card(
            "Update Status",
            if status.feed_configured {
                "Configured"
            } else {
                "Not Configured"
            },
            if status.feed_configured {
                StatusTone::Success
            } else {
                StatusTone::Warning
            },
            status_body.into(),
        ),
        status_card("Policy & Channel", channel, StatusTone::Info, policy_body.into()),
        status_card(
            "Verification Architecture",
            "Verification Ready",
            StatusTone::Info,
            security_body.into(),
        ),
    ]
    .spacing(16)
    .width(Length::Fill);

    scrollable(root).height(Length::Fill).into()
}
