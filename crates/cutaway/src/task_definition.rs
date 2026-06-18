use serde::Serialize;

use crate::{ComponentId, TaskId};

/// Static metadata describing a task exposed by a component.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskDefinition {
    /// Stable task identifier.
    pub id: TaskId,

    /// Component that owns this task.
    pub component_id: ComponentId,

    /// Human-readable task label.
    pub label: String,

    /// Short explanation of what this task represents.
    pub description: String,
}
