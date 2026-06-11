use std::collections::BTreeMap;

use serde::Serialize;

use crate::component_metrics::ComponentMetrics;

/// Component entry returned in the inventory graph.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Component {
    /// Stable component identifier within the inventory.
    pub id: String,

    /// Human-readable component name.
    pub name: String,

    /// Current known health state.
    pub status: String,

    /// Short human-readable summary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    /// Labels for filtering and grouping.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,

    /// Lightweight runtime metrics, when requested and available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metrics: Option<ComponentMetrics>,

    /// Non-secret configuration summary, when requested and available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub configuration: Option<BTreeMap<String, String>>,
}
