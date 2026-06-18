use serde::Deserialize;

use crate::get_component_inventory_request::GetComponentInventoryRequest;
use crate::get_metric_values_request::GetMetricValuesRequest;
use crate::get_task_executions_request::GetTaskExecutionsRequest;

/// JSON API request accepted by the Cutaway handler.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type")]
pub enum ApiRequest {
    /// Retrieves a graph-ready component inventory snapshot.
    #[serde(rename = "getComponentInventory", rename_all = "camelCase")]
    ComponentInventory(GetComponentInventoryRequest),

    /// Retrieves current metric values.
    #[serde(rename = "getMetricValues", rename_all = "camelCase")]
    MetricValues(GetMetricValuesRequest),

    /// Retrieves task executions.
    #[serde(rename = "getTaskExecutions", rename_all = "camelCase")]
    TaskExecutions(GetTaskExecutionsRequest),
}
