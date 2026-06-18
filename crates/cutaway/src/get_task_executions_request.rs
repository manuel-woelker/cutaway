use serde::Deserialize;

use crate::{ComponentId, TaskExecutionOutcome, TaskId};

/// Request fields for retrieving task executions.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetTaskExecutionsRequest {
    /// Optional component IDs to include.
    #[serde(default)]
    pub component_ids: Vec<ComponentId>,

    /// Optional task IDs to include.
    #[serde(default)]
    pub task_ids: Vec<TaskId>,

    /// Optional outcome filter.
    #[serde(default)]
    pub outcome: Option<TaskExecutionOutcome>,

    /// Optional maximum number of executions to return.
    #[serde(default)]
    pub limit: Option<usize>,
}
