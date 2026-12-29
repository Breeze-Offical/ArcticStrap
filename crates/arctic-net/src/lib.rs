//! Independent network diagnostics for ArcticStrap.
//!
//! Security boundaries:
//! - Preserves official Roblox authentication and proprietary networking.
//! - Uses only standard DNS resolution and TCP connect probes.
//! - Never intercepts, proxies, or claims to measure proprietary Roblox
//!   in-game replication latency when probing a generic endpoint.

pub mod diagnostics;
pub mod stats;

pub use diagnostics::{
    DiagnosticReport, DiagnosticsConfig, DnsResult, PacketLossStatus, ProbeMethod, TcpProbeResult,
    probe_tcp_connect, resolve_dns, run_diagnostics,
};
pub use stats::{LatencyStats, calculate_latency_stats};
