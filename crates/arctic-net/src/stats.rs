//! Pure statistical helpers for latency, jitter, and loss calculations.

use serde::{Deserialize, Serialize};

/// Computed timing statistics from a sequence of successful probe RTT samples.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LatencyStats {
    /// Minimum observed round-trip time in milliseconds.
    pub min_ms: f64,
    /// Mean observed round-trip time in milliseconds.
    pub avg_ms: f64,
    /// Maximum observed round-trip time in milliseconds.
    pub max_ms: f64,
    /// Jitter in milliseconds, computed as the mean absolute difference between
    /// consecutive successful samples (`None` if fewer than 2 samples succeeded).
    pub jitter_ms: Option<f64>,
    /// Number of successful samples included in these statistics.
    pub sample_count: usize,
}

/// Computes min, average, max, and consecutive-delta jitter from RTT samples (ms).
///
/// Returns `None` if `samples_ms` is empty or contains non-finite values.
pub fn calculate_latency_stats(samples_ms: &[f64]) -> Option<LatencyStats> {
    if samples_ms.is_empty() || samples_ms.iter().any(|v| !v.is_finite() || *v < 0.0) {
        return None;
    }

    let mut min_ms = f64::INFINITY;
    let mut max_ms = f64::NEG_INFINITY;
    let mut sum = 0.0_f64;

    for &sample in samples_ms {
        if sample < min_ms {
            min_ms = sample;
        }
        if sample > max_ms {
            max_ms = sample;
        }
        sum += sample;
    }

    let avg_ms = sum / (samples_ms.len() as f64);

    let jitter_ms = if samples_ms.len() >= 2 {
        let mut delta_sum = 0.0_f64;
        for window in samples_ms.windows(2) {
            delta_sum += (window[1] - window[0]).abs();
        }
        Some(delta_sum / ((samples_ms.len() - 1) as f64))
    } else {
        None
    };

    Some(LatencyStats {
        min_ms,
        avg_ms,
        max_ms,
        jitter_ms,
        sample_count: samples_ms.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_stats_and_jitter() {
        let stats = calculate_latency_stats(&[10.0, 20.0, 14.0]).unwrap();
        assert_eq!(stats.min_ms, 10.0);
        assert_eq!(stats.max_ms, 20.0);
        assert!((stats.avg_ms - 14.666_666_666_7).abs() < 1e-6);
        // |20 - 10| = 10, |14 - 20| = 6 -> avg jitter = 8.0
        assert_eq!(stats.jitter_ms, Some(8.0));
        assert_eq!(stats.sample_count, 3);
    }

    #[test]
    fn returns_none_for_empty_or_invalid_samples() {
        assert!(calculate_latency_stats(&[]).is_none());
        assert!(calculate_latency_stats(&[-1.0, 5.0]).is_none());
        assert!(calculate_latency_stats(&[f64::NAN]).is_none());
    }

    #[test]
    fn jitter_is_none_for_single_sample() {
        let stats = calculate_latency_stats(&[12.5]).unwrap();
        assert_eq!(stats.jitter_ms, None);
    }
}
