//! Navigation routes for the ArcticStrap Iced shell.

/// Top-level pages in the ArcticStrap graphical interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    /// Overview dashboard.
    #[default]
    Dashboard,
    /// Official Roblox installation, config backup, and profile management.
    Roblox,
    /// Independent DNS & TCP handshake diagnostics.
    Network,
    /// Persistent validated settings.
    Settings,
    /// Update status, policy, and verification readiness.
    Updates,
    /// Bounded sanitized runtime log viewer.
    Logs,
}

impl Page {
    /// Ordered list of navigation pages rendered in the sidebar.
    pub const ALL: [Self; 6] = [
        Self::Dashboard,
        Self::Roblox,
        Self::Network,
        Self::Settings,
        Self::Updates,
        Self::Logs,
    ];

    /// Short display label used in the sidebar and page header.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Roblox => "Roblox",
            Self::Network => "Network",
            Self::Settings => "Settings",
            Self::Updates => "Updates",
            Self::Logs => "Logs",
        }
    }

    /// Brief description shown under the page heading.
    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::Dashboard => "Runtime overview and quick status summary.",
            Self::Roblox => "Official Roblox Player discovery, config backups, and profiles.",
            Self::Network => "Independent DNS resolution and TCP handshake diagnostics.",
            Self::Settings => "Validated persistent preferences and update policy.",
            Self::Updates => "Signed update verification architecture and availability.",
            Self::Logs => "Bounded, sanitized tail of the rotating application log.",
        }
    }

    /// Keyboard shortcut hint shown for accessibility and quick navigation.
    pub const fn shortcut_hint(self) -> &'static str {
        match self {
            Self::Dashboard => "Ctrl+1",
            Self::Roblox => "Ctrl+2",
            Self::Network => "Ctrl+3",
            Self::Settings => "Ctrl+4",
            Self::Updates => "Ctrl+5",
            Self::Logs => "Ctrl+6",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_page_is_dashboard() {
        assert_eq!(Page::default(), Page::Dashboard);
    }

    #[test]
    fn all_pages_have_labels_and_shortcuts() {
        for page in Page::ALL {
            assert!(!page.label().is_empty());
            assert!(!page.subtitle().is_empty());
            assert!(page.shortcut_hint().starts_with("Ctrl+"));
        }
    }
}
