//! ArcticStrap graphical launcher interface (Iced 0.13, Stages 2.0–2.5).
//!
//! Keeps all UI state, routing, reusable components, and presentation separated
//! from backend logic (`arctic-core`, `arctic-platform`, `arctic-roblox`,
//! `arctic-net`, `arctic-updater`).

pub mod app;
pub mod components;
pub mod pages;
pub mod route;
pub mod theme;

pub use app::{ArcticStrapApp, DEFAULT_WINDOW_SIZE, Message};
pub use pages::dashboard::{
    DashboardState, NetworkOverviewState, RobloxLoadState, RobloxSummary, SystemOverview,
};
pub use route::Page;

use arctic_core::{ArcticError, Result};

/// Launches the ArcticStrap Iced graphical interface.
pub fn run() -> Result<()> {
    iced::application(
        ArcticStrapApp::title,
        ArcticStrapApp::update,
        ArcticStrapApp::view,
    )
    .subscription(ArcticStrapApp::subscription)
    .theme(ArcticStrapApp::theme)
    .window_size(DEFAULT_WINDOW_SIZE)
    .centered()
    .run_with(ArcticStrapApp::new)
    .map_err(|err| ArcticError::Platform(format!("failed to run Iced UI: {err}")))
}
