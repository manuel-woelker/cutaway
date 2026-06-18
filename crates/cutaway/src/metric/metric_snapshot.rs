use serde::Serialize;

use crate::{ComponentId, MetricId};

/// Current value for a metric.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricSample {
    /// Metric that produced this value.
    pub metric_id: MetricId,

    /// Component that owns the metric.
    pub component_id: ComponentId,

    /// Latest metric value.
    pub value: f64,

    /// Unix epoch milliseconds when Cutaway recorded this value.
    pub updated_at: u64,
}

/// Snapshot of current metric values.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricSnapshot {
    /// Unix epoch milliseconds when the snapshot was produced.
    pub generated_at: u64,

    /// Current metric values.
    pub values: Vec<MetricSample>,
}
