use std::collections::BTreeMap;

use serde::Serialize;

use crate::component_id::ComponentId;
use crate::component_layout_hints::ComponentLayoutHints;
use crate::metric_definition::MetricDefinition;
use crate::task_definition::TaskDefinition;

/// Component entry returned in the inventory graph.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Component {
    /// Stable component identifier within the inventory.
    pub id: ComponentId,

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

    /// Optional graph layout guidance.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout_hints: Option<ComponentLayoutHints>,

    /// Metric definitions, when requested and available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metrics: Option<Vec<MetricDefinition>>,

    /// Task definitions, when requested and available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tasks: Option<Vec<TaskDefinition>>,

    /// Non-secret configuration summary, when requested and available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub configuration: Option<BTreeMap<String, String>>,

    /// High-signal configuration values intended for graph labels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_configuration: Option<BTreeMap<String, String>>,
}
