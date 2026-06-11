use serde::Serialize;

/// Directed dependency edge between two components.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ComponentDependency {
    /// Source component ID.
    pub from: String,

    /// Target component ID.
    pub to: String,

    /// Short display label for graph edges.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}
