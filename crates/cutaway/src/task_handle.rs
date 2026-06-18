use crate::task_execution_store::{TaskExecution, TaskExecutionStore};
use crate::{ComponentId, TaskId};

/// Cloneable handle for beginning executions of a registered task.
#[derive(Debug, Clone)]
pub struct TaskHandle {
    pub(crate) task_id: TaskId,
    pub(crate) component_id: ComponentId,
    pub(crate) executions: TaskExecutionStore,
}

impl TaskHandle {
    pub(crate) fn new(
        task_id: TaskId,
        component_id: ComponentId,
        executions: TaskExecutionStore,
    ) -> Self {
        Self {
            task_id,
            component_id,
            executions,
        }
    }

    /// Returns the task ID.
    pub fn task_id(&self) -> &TaskId {
        &self.task_id
    }

    /// Begins a concrete execution of this task.
    pub fn begin_execution(&self) -> TaskExecution {
        self.executions
            .begin(self.task_id.clone(), self.component_id.clone())
    }

    /// Runs a closure as one task execution.
    pub fn run_execution<T, E>(
        &self,
        f: impl FnOnce(&mut TaskExecution) -> Result<T, E>,
    ) -> Result<T, E> {
        let mut execution = self.begin_execution();

        match f(&mut execution) {
            Ok(value) => {
                execution.finish_success();
                Ok(value)
            }
            Err(error) => {
                execution.finish_failure();
                Err(error)
            }
        }
    }
}
