use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{ComponentId, TaskExecutionId, TaskExecutionOutcome, TaskId};

/// Persisted event for reconstructing task execution history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum TaskPersistenceEvent {
    /// A task execution started.
    ExecutionStarted {
        /// Stable ID for the execution instance.
        id: TaskExecutionId,

        /// Task definition this execution belongs to.
        task_id: TaskId,

        /// Component that owns the task.
        component_id: ComponentId,

        /// Unix epoch milliseconds when the event was recorded.
        timestamp: u64,
    },

    /// A parameter was set on an execution.
    ParameterSet {
        /// Execution instance being updated.
        execution_id: TaskExecutionId,

        /// Unix epoch milliseconds when the event was recorded.
        timestamp: u64,

        /// Parameter key.
        key: String,

        /// Parameter value.
        value: String,
    },

    /// A message was added to an execution.
    MessageAdded {
        /// Execution instance being updated.
        execution_id: TaskExecutionId,

        /// Unix epoch milliseconds when the event was recorded.
        timestamp: u64,

        /// Human-readable message.
        message: String,
    },

    /// Progress fields were added to an execution.
    ProgressAdded {
        /// Execution instance being updated.
        execution_id: TaskExecutionId,

        /// Unix epoch milliseconds when the event was recorded.
        timestamp: u64,

        /// Non-secret progress fields.
        fields: BTreeMap<String, String>,
    },

    /// A result field was set on an execution.
    ResultSet {
        /// Execution instance being updated.
        execution_id: TaskExecutionId,

        /// Unix epoch milliseconds when the event was recorded.
        timestamp: u64,

        /// Result key.
        key: String,

        /// Result value.
        value: String,
    },

    /// A task execution finished.
    ExecutionFinished {
        /// Execution instance being updated.
        execution_id: TaskExecutionId,

        /// Unix epoch milliseconds when the event was recorded.
        timestamp: u64,

        /// Completion outcome.
        outcome: TaskExecutionOutcome,
    },
}

impl TaskPersistenceEvent {
    pub(crate) fn timestamp(&self) -> u64 {
        match self {
            Self::ExecutionStarted { timestamp, .. }
            | Self::ParameterSet { timestamp, .. }
            | Self::MessageAdded { timestamp, .. }
            | Self::ProgressAdded { timestamp, .. }
            | Self::ResultSet { timestamp, .. }
            | Self::ExecutionFinished { timestamp, .. } => *timestamp,
        }
    }
}
