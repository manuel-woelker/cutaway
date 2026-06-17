use serde::Deserialize;

use crate::{ComponentId, MetricId};

/// Request fields for retrieving current metric values.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetMetricValuesRequest {
    /// Optional component IDs to include.
    #[serde(default)]
    pub component_ids: Vec<ComponentId>,

    /// Optional metric IDs to include.
    #[serde(default)]
    pub metric_ids: Vec<MetricId>,
}
