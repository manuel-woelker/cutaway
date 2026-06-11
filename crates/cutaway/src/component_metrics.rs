use serde::Serialize;

/// Lightweight runtime metrics for a component.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentMetrics {
    /// Current representative latency in milliseconds.
    pub latency_ms: u32,

    /// Current request volume per minute.
    pub requests_per_minute: u32,

    /// Current error rate as a percentage.
    pub error_rate: f32,
}
