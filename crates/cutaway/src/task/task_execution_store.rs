use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::RwLock;

use crate::{
    ComponentId, TaskExecutionEvent, TaskExecutionEventType, TaskExecutionId, TaskExecutionOutcome,
    TaskExecutionSnapshot, TaskExecutionSnapshotList, TaskId,
};

/// Shared in-process store for task executions.
#[derive(Clone)]
pub(crate) struct TaskExecutionStore {
    inner: Arc<RwLock<Vec<TaskExecutionRecord>>>,
    now: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl std::fmt::Debug for TaskExecutionStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TaskExecutionStore").finish_non_exhaustive()
    }
}

impl Default for TaskExecutionStore {
    fn default() -> Self {
        Self::new(system_time_epoch_millis)
    }
}

impl TaskExecutionStore {
    fn new(now: impl Fn() -> u64 + Send + Sync + 'static) -> Self {
        Self {
            inner: Arc::new(RwLock::new(Vec::new())),
            now: Arc::new(now),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_clock(now: impl Fn() -> u64 + Send + Sync + 'static) -> Self {
        Self::new(now)
    }

    pub(crate) fn begin(&self, task_id: TaskId, component_id: ComponentId) -> TaskExecution {
        let timestamp = (self.now)();
        let mut executions = self.inner.write();
        let index = executions.len();
        let id = TaskExecutionId::generate();

        executions.push(TaskExecutionRecord {
            id: id.clone(),
            task_id: task_id.clone(),
            component_id: component_id.clone(),
            started_at: timestamp,
            finished_at: None,
            parameters: BTreeMap::new(),
            events: vec![TaskExecutionEvent {
                timestamp,
                event_type: TaskExecutionEventType::Started,
                message: None,
                fields: BTreeMap::new(),
            }],
            outcome: None,
            result: BTreeMap::new(),
        });

        TaskExecution {
            store: self.clone(),
            index,
            finished: false,
        }
    }

    pub(crate) fn snapshot(
        &self,
        component_ids: &[ComponentId],
        task_ids: &[TaskId],
        outcome: Option<TaskExecutionOutcome>,
        limit: Option<usize>,
    ) -> TaskExecutionSnapshotList {
        let generated_at = (self.now)();
        let executions = self.inner.read();
        let mut matches = executions
            .iter()
            .filter(|execution| {
                component_ids.is_empty()
                    || component_ids.iter().any(|id| id == &execution.component_id)
            })
            .filter(|execution| {
                task_ids.is_empty() || task_ids.iter().any(|id| id == &execution.task_id)
            })
            .filter(|execution| outcome.is_none_or(|outcome| execution.outcome == Some(outcome)))
            .map(TaskExecutionRecord::to_snapshot)
            .collect::<Vec<_>>();

        matches.sort_by(|left, right| right.started_at.cmp(&left.started_at));

        if let Some(limit) = limit {
            matches.truncate(limit);
        }

        TaskExecutionSnapshotList {
            generated_at,
            executions: matches,
        }
    }

    fn update(&self, index: usize, f: impl FnOnce(&mut TaskExecutionRecord, u64)) {
        let timestamp = (self.now)();
        let mut executions = self.inner.write();

        if let Some(execution) = executions.get_mut(index) {
            f(execution, timestamp);
        }
    }
}

/// Mutable handle for one task execution.
#[must_use = "dropping an unfinished task execution records it as cancelled"]
pub struct TaskExecution {
    store: TaskExecutionStore,
    index: usize,
    finished: bool,
}

impl TaskExecution {
    /// Adds or updates a non-secret execution parameter.
    pub fn set_parameter(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();

        self.store.update(self.index, |execution, _timestamp| {
            execution.parameters.insert(key, value);
        });
    }

    /// Adds an informational message event.
    pub fn message(&mut self, message: impl Into<String>) {
        let message = message.into();

        self.store.update(self.index, |execution, timestamp| {
            execution.events.push(TaskExecutionEvent {
                timestamp,
                event_type: TaskExecutionEventType::Message,
                message: Some(message),
                fields: BTreeMap::new(),
            });
        });
    }

    /// Adds a progress event with non-secret fields.
    pub fn progress(&mut self, fields: impl IntoIterator<Item = (String, String)>) {
        let fields = fields.into_iter().collect();

        self.store.update(self.index, |execution, timestamp| {
            execution.events.push(TaskExecutionEvent {
                timestamp,
                event_type: TaskExecutionEventType::Progress,
                message: None,
                fields,
            });
        });
    }

    /// Adds or updates a compact non-secret result field.
    pub fn set_result(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();

        self.store.update(self.index, |execution, _timestamp| {
            execution.result.insert(key, value);
        });
    }

    /// Marks the execution as successful.
    pub fn finish_success(&mut self) {
        self.finish(TaskExecutionOutcome::Success);
    }

    /// Marks the execution as failed.
    pub fn finish_failure(&mut self) {
        self.finish(TaskExecutionOutcome::Failure);
    }

    /// Marks the execution as cancelled.
    pub fn finish_cancelled(&mut self) {
        self.finish(TaskExecutionOutcome::Cancelled);
    }

    fn finish(&mut self, outcome: TaskExecutionOutcome) {
        if self.finished {
            return;
        }

        self.store.update(self.index, |execution, timestamp| {
            if execution.outcome.is_some() {
                return;
            }

            execution.finished_at = Some(timestamp);
            execution.outcome = Some(outcome);
            execution.events.push(TaskExecutionEvent {
                timestamp,
                event_type: TaskExecutionEventType::Finished,
                message: None,
                fields: BTreeMap::new(),
            });
        });
        self.finished = true;
    }
}

impl Drop for TaskExecution {
    fn drop(&mut self) {
        if !self.finished {
            self.finish_cancelled();
        }
    }
}

#[derive(Clone, Debug)]
struct TaskExecutionRecord {
    id: TaskExecutionId,
    task_id: TaskId,
    component_id: ComponentId,
    started_at: u64,
    finished_at: Option<u64>,
    parameters: BTreeMap<String, String>,
    events: Vec<TaskExecutionEvent>,
    outcome: Option<TaskExecutionOutcome>,
    result: BTreeMap<String, String>,
}

impl TaskExecutionRecord {
    fn to_snapshot(&self) -> TaskExecutionSnapshot {
        TaskExecutionSnapshot {
            id: self.id.clone(),
            task_id: self.task_id.clone(),
            component_id: self.component_id.clone(),
            started_at: self.started_at,
            finished_at: self.finished_at,
            parameters: self.parameters.clone(),
            events: self.events.clone(),
            outcome: self.outcome,
            result: self.result.clone(),
        }
    }
}

fn system_time_epoch_millis() -> u64 {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();

    duration.as_millis().try_into().unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::TaskExecutionStore;
    use crate::{TaskExecutionOutcome, TaskId};

    #[test]
    fn records_successful_task_executions() {
        let now = Arc::new(AtomicU64::new(1000));
        let store = {
            let now = Arc::clone(&now);
            TaskExecutionStore::with_clock(move || now.load(Ordering::Relaxed))
        };

        {
            let mut execution = store.begin(TaskId::from("http.request"), "api-gateway".into());
            execution.set_parameter("method", "GET");
            now.store(1001, Ordering::Relaxed);
            execution.message("Routing request");
            execution.set_result("http.status", "200");
            now.store(1002, Ordering::Relaxed);
            execution.finish_success();
        }

        let snapshot = store.snapshot(&[], &[], None, None);
        let execution = &snapshot.executions[0];

        assert_eq!(execution.task_id, "http.request");
        assert_eq!(execution.component_id, "api-gateway");
        assert_eq!(execution.started_at, 1000);
        assert_eq!(execution.finished_at, Some(1002));
        assert_eq!(execution.parameters.get("method").unwrap(), "GET");
        assert_eq!(execution.result.get("http.status").unwrap(), "200");
        assert_eq!(execution.outcome, Some(TaskExecutionOutcome::Success));
        assert_eq!(execution.events.len(), 3);
    }

    #[test]
    fn dropped_task_executions_are_cancelled() {
        let store = TaskExecutionStore::with_clock(|| 1000);

        {
            let _execution = store.begin(TaskId::from("cache.refresh"), "worker".into());
        }

        let snapshot = store.snapshot(&[], &[], None, None);

        assert_eq!(
            snapshot.executions[0].outcome,
            Some(TaskExecutionOutcome::Cancelled)
        );
    }
}
