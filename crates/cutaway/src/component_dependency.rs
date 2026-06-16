use serde::Serialize;

use crate::id_string::IdString;

/// Directed dependency edge between two components.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ComponentDependency {
    /// Source component ID.
    pub from: IdString,

    /// Target component ID.
    pub to: IdString,

    /// Short display label for graph edges.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}
