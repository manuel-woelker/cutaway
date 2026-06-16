use serde::Serialize;

use crate::component_id::ComponentId;

/// Directed dependency edge between two components.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ComponentDependency {
    /// Source component ID.
    pub from: ComponentId,

    /// Target component ID.
    pub to: ComponentId,

    /// Short display label for graph edges.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}
