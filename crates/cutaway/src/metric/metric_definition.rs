use serde::Serialize;

use crate::{ComponentId, MetricId};

/// Static metadata describing a metric exposed by a component.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricDefinition {
    /// Stable metric identifier.
    pub id: MetricId,

    /// Component that owns this metric.
    pub component_id: ComponentId,

    /// Human-readable metric label.
    pub label: String,

    /// Human-readable description of the measured value.
    pub description: String,

    /// Display unit, such as `ms`, `%`, or `requests/min`.
    pub unit: String,
}
