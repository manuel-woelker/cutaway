use serde::Serialize;

use crate::component::Component;
use crate::component_dependency::ComponentDependency;

/// Graph-ready component inventory snapshot.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentInventory {
    /// Stable identifier for this inventory snapshot.
    pub inventory_id: String,

    /// Timestamp describing when the snapshot was generated.
    pub generated_at: String,

    /// Environment represented by this snapshot.
    pub environment: String,

    /// Components discovered in the snapshot.
    pub components: Vec<Component>,

    /// Directed dependencies between components.
    pub dependencies: Vec<ComponentDependency>,
}
