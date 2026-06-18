use serde::Deserialize;

/// Request fields for retrieving the current component inventory.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetComponentInventoryRequest {
    /// Optional target environment, such as local, staging, or production.
    pub environment: Option<String>,

    /// Whether metric definitions should be included.
    #[serde(default = "default_include_metrics")]
    pub include_metrics: bool,

    /// Whether task definitions should be included.
    #[serde(default = "default_include_tasks")]
    pub include_tasks: bool,

    /// Whether non-secret configuration summaries should be included.
    #[serde(default)]
    pub include_configuration: bool,
}

fn default_include_metrics() -> bool {
    true
}

fn default_include_tasks() -> bool {
    true
}
