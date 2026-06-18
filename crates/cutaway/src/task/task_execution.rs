use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{ComponentId, TaskExecutionId, TaskId};

/// Outcome recorded for a completed task execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TaskExecutionOutcome {
    /// The task execution completed successfully.
    Success,

    /// The task execution failed.
    Failure,

    /// The task execution was dropped or cancelled before explicit completion.
    Cancelled,
}

/// Event type recorded during a task execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TaskExecutionEventType {
    /// The task execution began.
    Started,

    /// The task execution emitted an informational message.
    Message,

    /// The task execution reported progress.
    Progress,

    /// The task execution finished.
    Finished,
}

/// Timestamped event generated during one task execution.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskExecutionEvent {
    /// Unix epoch milliseconds when the event was recorded.
    pub timestamp: u64,

    /// Event classification.
    pub event_type: TaskExecutionEventType,

    /// Optional short human-readable message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,

    /// Optional non-secret event fields.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, String>,
}

/// Serializable view of one task execution.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskExecutionSnapshot {
    /// Stable ID for this execution instance.
    pub id: TaskExecutionId,

    /// Task definition this execution belongs to.
    pub task_id: TaskId,

    /// Component that owns the task.
    pub component_id: ComponentId,

    /// Unix epoch milliseconds when execution started.
    pub started_at: u64,

    /// Unix epoch milliseconds when execution finished.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<u64>,

    /// Non-secret execution parameters.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parameters: BTreeMap<String, String>,

    /// Events recorded during execution.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<TaskExecutionEvent>,

    /// Completion outcome.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<TaskExecutionOutcome>,

    /// Optional compact result fields.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub result: BTreeMap<String, String>,
}

/// Snapshot of task executions known by Cutaway.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskExecutionSnapshotList {
    /// Unix epoch milliseconds when this snapshot was generated.
    pub generated_at: u64,

    /// Matching task executions.
    pub executions: Vec<TaskExecutionSnapshot>,
}
