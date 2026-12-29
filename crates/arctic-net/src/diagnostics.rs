//! DNS resolution and TCP handshake diagnostic probes.

use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use arctic_core::{ArcticError, Result};
use serde::{Deserialize, Serialize};

use crate::stats::{LatencyStats, calculate_latency_stats};

/// Maximum probe samples allowed per diagnostic invocation.
const MAX_SAMPLES: u32 = 20;
/// Maximum timeout per probe sample.
const MAX_TIMEOUT_MS: u64 = 10_000;

/// Method used for a connectivity measurement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProbeMethod {
    /// Unprivileged TCP three-way handshake timing (`TcpStream::connect_timeout`).
    TcpHandshake,
}

/// Configuration for a single diagnostic run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticsConfig {
    /// Hostname or IP literal to diagnose.
    pub host: String,
    /// TCP port to connect to (e.g. `443`).
    pub port: u16,
    /// Number of sequential TCP handshake probe attempts (`1..=20`).
    pub samples: u32,
    /// Per-attempt connection timeout in milliseconds (`100..=10_000`).
    pub timeout_ms: u64,
    /// Optional delay between probe attempts in milliseconds.
    pub interval_ms: u64,
}

impl DiagnosticsConfig {
    /// Creates a conservative HTTPS diagnostic configuration for `host`.
    pub fn https_default(host: impl Into<String>) -> Self {
        Self {
            host: host.into(),
            port: 443,
            samples: 4,
            timeout_ms: 2_000,
            interval_ms: 100,
        }
    }

    /// Validates target host and bounded sampling parameters.
    pub fn validate(&self) -> Result<()> {
        let host = self.host.trim();
        if host.is_empty() {
            return Err(ArcticError::Config(
                "diagnostic host must not be empty".to_string(),
            ));
        }
        if host.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(ArcticError::Config(format!(
                "diagnostic host {host:?} contains invalid whitespace or control characters"
            )));
        }
        if self.port == 0 {
            return Err(ArcticError::Config(
                "diagnostic port must be greater than 0".to_string(),
            ));
        }
        if !(1..=MAX_SAMPLES).contains(&self.samples) {
            return Err(ArcticError::Config(format!(
                "diagnostic samples must be in 1..={MAX_SAMPLES}"
            )));
        }
        if !(100..=MAX_TIMEOUT_MS).contains(&self.timeout_ms) {
            return Err(ArcticError::Config(format!(
                "diagnostic timeout_ms must be in 100..={MAX_TIMEOUT_MS}"
            )));
        }
        Ok(())
    }
}

/// Outcome of DNS resolution for a host and port.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DnsResult {
    /// Whether DNS resolution succeeded with at least one address.
    pub resolved: bool,
    /// Resolved socket address strings (empty on failure).
    pub addresses: Vec<String>,
    /// Elapsed DNS resolution time in milliseconds.
    pub duration_ms: f64,
    /// Error description if resolution failed.
    pub error: Option<String>,
}

/// Distinguishes measured loss rates from unavailable measurements.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PacketLossStatus {
    /// Measured TCP connection attempt failure rate across the probe sequence.
    /// Note: this reflects TCP handshake failures, not ICMP or UDP game-packet loss.
    Measured {
        /// Total attempts made.
        sent: u32,
        /// Attempts that failed or timed out.
        failed: u32,
        /// Failure percentage (`0.0..=100.0`).
        failure_pct: f64,
    },
    /// Measurement could not be obtained (e.g. unprivileged ICMP or no probe run).
    Unavailable {
        /// Explanation of why this metric is unavailable.
        reason: String,
    },
}

/// Outcome of sequential TCP connect probes against a resolved socket address.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TcpProbeResult {
    /// Probe method used.
    pub method: ProbeMethod,
    /// Concrete address that was probed.
    pub target_addr: String,
    /// Individual successful handshake RTT samples in milliseconds.
    pub rtt_samples_ms: Vec<f64>,
    /// Aggregate latency and jitter statistics (`None` if no attempt succeeded).
    pub stats: Option<LatencyStats>,
    /// Measured TCP connection failure rate.
    pub tcp_failure_rate: PacketLossStatus,
    /// Errors encountered on failed probe attempts.
    pub errors: Vec<String>,
}

/// Complete structured report produced by [`run_diagnostics`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticReport {
    /// Host that was probed.
    pub host: String,
    /// Port that was probed.
    pub port: u16,
    /// DNS resolution outcome.
    pub dns: DnsResult,
    /// TCP connect probe outcome (`None` if DNS resolution failed).
    pub tcp_probe: Option<TcpProbeResult>,
    /// ICMP ping / packet-loss status (explicitly unavailable without raw sockets).
    pub icmp_packet_loss: PacketLossStatus,
    /// Explicit disclaimer clarifying measurement scope.
    pub scope_note: String,
}

/// Performs DNS resolution using the OS resolver and records elapsed duration.
pub fn resolve_dns(host: &str, port: u16) -> (DnsResult, Vec<SocketAddr>) {
    let start = Instant::now();
    let result = (host, port).to_socket_addrs();
    let duration_ms = start.elapsed().as_secs_f64() * 1_000.0;

    match result {
        Ok(iter) => {
            let addrs: Vec<SocketAddr> = iter.collect();
            if addrs.is_empty() {
                (
                    DnsResult {
                        resolved: false,
                        addresses: Vec::new(),
                        duration_ms,
                        error: Some("DNS resolver returned no addresses".to_string()),
                    },
                    Vec::new(),
                )
            } else {
                let formatted = addrs.iter().map(ToString::to_string).collect();
                (
                    DnsResult {
                        resolved: true,
                        addresses: formatted,
                        duration_ms,
                        error: None,
                    },
                    addrs,
                )
            }
        }
        Err(err) => (
            DnsResult {
                resolved: false,
                addresses: Vec::new(),
                duration_ms,
                error: Some(err.to_string()),
            },
            Vec::new(),
        ),
    }
}

/// Executes sequential unprivileged TCP handshake probes against `addr`.
pub fn probe_tcp_connect(
    addr: SocketAddr,
    samples: u32,
    timeout: Duration,
    interval: Duration,
) -> TcpProbeResult {
    let mut rtt_samples_ms = Vec::new();
    let mut errors = Vec::new();
    let mut failed: u32 = 0;

    for idx in 0..samples {
        let start = Instant::now();
        match TcpStream::connect_timeout(&addr, timeout) {
            Ok(stream) => {
                let elapsed_ms = start.elapsed().as_secs_f64() * 1_000.0;
                rtt_samples_ms.push(elapsed_ms);
                drop(stream);
            }
            Err(err) => {
                failed = failed.saturating_add(1);
                errors.push(format!("attempt {}: {err}", idx + 1));
            }
        }

        if idx + 1 < samples && !interval.is_zero() {
            std::thread::sleep(interval);
        }
    }

    let stats = calculate_latency_stats(&rtt_samples_ms);
    let tcp_failure_rate = if samples == 0 {
        PacketLossStatus::Unavailable {
            reason: "no probe attempts requested".to_string(),
        }
    } else {
        PacketLossStatus::Measured {
            sent: samples,
            failed,
            failure_pct: (f64::from(failed) / f64::from(samples)) * 100.0,
        }
    };

    TcpProbeResult {
        method: ProbeMethod::TcpHandshake,
        target_addr: addr.to_string(),
        rtt_samples_ms,
        stats,
        tcp_failure_rate,
        errors,
    }
}

/// Runs independent DNS and TCP handshake diagnostics for `config`.
///
/// Always clarifies that results reflect DNS + TCP handshake reachability to
/// the specified host and **not** proprietary Roblox game-server latency.
pub fn run_diagnostics(config: &DiagnosticsConfig) -> Result<DiagnosticReport> {
    config.validate()?;
    let host = config.host.trim();
    let (dns, addrs) = resolve_dns(host, config.port);

    let tcp_probe = addrs.first().copied().map(|addr| {
        probe_tcp_connect(
            addr,
            config.samples,
            Duration::from_millis(config.timeout_ms),
            Duration::from_millis(config.interval_ms),
        )
    });

    let icmp_packet_loss = PacketLossStatus::Unavailable {
        reason: "ICMP echo probes are not performed (requires platform ICMP APIs or elevated \
                 privileges); see tcp_probe.tcp_failure_rate for TCP handshake failure rate"
            .to_string(),
    };

    let scope_note = format!(
        "Measured DNS resolution and TCP handshake RTT to {host}:{}. This does not measure \
         proprietary Roblox in-game replication or game-server latency.",
        config.port
    );

    Ok(DiagnosticReport {
        host: host.to_string(),
        port: config.port,
        dns,
        tcp_probe,
        icmp_packet_loss,
        scope_note,
    })
}
