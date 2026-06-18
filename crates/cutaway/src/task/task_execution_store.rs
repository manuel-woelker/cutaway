use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::RwLock;

use crate::task::{TaskPersistenceError, TaskPersistenceEvent, TaskPersistenceSink};
use crate::{
    ComponentId, TaskExecutionEvent, TaskExecutionEventType, TaskExecutionId, TaskExecutionOutcome,
    TaskExecutionSnapshot, TaskExecutionSnapshotList, TaskId,
};

/// Shared in-process store for task executions.
#[derive(Clone)]
pub(crate) struct TaskExecutionStore {
    inner: Arc<RwLock<Vec<TaskExecutionRecord>>>,
    persistence: TaskPersistenceSink,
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
        Self::with_sink(now, TaskPersistenceSink::in_memory()).expect("in-memory load cannot fail")
    }

    pub(crate) fn with_persistence(
        persistence: TaskPersistenceSink,
    ) -> Result<Self, TaskPersistenceError> {
        Self::with_sink(system_time_epoch_millis, persistence)
    }

    fn with_sink(
        now: impl Fn() -> u64 + Send + Sync + 'static,
        persistence: TaskPersistenceSink,
    ) -> Result<Self, TaskPersistenceError> {
        Self {
            inner: Arc::new(RwLock::new(Vec::new())),
            persistence,
            now: Arc::new(now),
        }
        .load_persisted_events()
    }

    #[cfg(test)]
    pub(crate) fn with_clock(now: impl Fn() -> u64 + Send + Sync + 'static) -> Self {
        Self::new(now)
    }

    #[cfg(test)]
    pub(crate) fn with_clock_and_persistence(
        now: impl Fn() -> u64 + Send + Sync + 'static,
        persistence: TaskPersistenceSink,
    ) -> Result<Self, TaskPersistenceError> {
        Self::with_sink(now, persistence)
    }

    pub(crate) fn begin(&self, task_id: TaskId, component_id: ComponentId) -> TaskExecution {
        let timestamp = (self.now)();
        let id = TaskExecutionId::generate();
        let event = TaskPersistenceEvent::ExecutionStarted {
            id: id.clone(),
            task_id,
            component_id,
            timestamp,
        };
        let index = self.apply_and_record(event);

        TaskExecution {
            store: self.clone(),
            index,
            id,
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

    fn load_persisted_events(self) -> Result<Self, TaskPersistenceError> {
        let events = self.persistence.load()?;
        {
            let mut executions = self.inner.write();

            for event in events {
                apply_task_event(&mut executions, event);
            }
        }

        Ok(self)
    }

    fn apply_and_record(&self, event: TaskPersistenceEvent) -> usize {
        let index = {
            let mut executions = self.inner.write();
            apply_task_event(&mut executions, event.clone())
        };

        self.persistence.record(event);

        index
    }

    fn execution_id(&self, index: usize) -> Option<TaskExecutionId> {
        self.inner.read().get(index).map(|record| record.id.clone())
    }

    fn execution_has_outcome(&self, index: usize) -> bool {
        self.inner
            .read()
            .get(index)
            .and_then(|record| record.outcome)
            .is_some()
    }

    #[cfg(test)]
    pub(crate) fn shutdown_persistence(&self) -> Result<(), TaskPersistenceError> {
        self.persistence.shutdown()
    }

    pub(crate) fn dropped_persistence_events(&self) -> u64 {
        self.persistence.dropped_events()
    }
}

/// Mutable handle for one task execution.
#[must_use = "dropping an unfinished task execution records it as cancelled"]
pub struct TaskExecution {
    store: TaskExecutionStore,
    index: usize,
    id: TaskExecutionId,
    finished: bool,
}

impl TaskExecution {
    /// Adds or updates a non-secret execution parameter.
    pub fn set_parameter(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        let timestamp = (self.store.now)();

        self.store
            .apply_and_record(TaskPersistenceEvent::ParameterSet {
                execution_id: self.id.clone(),
                timestamp,
                key,
                value,
            });
    }

    /// Adds an informational message event.
    pub fn message(&mut self, message: impl Into<String>) {
        let message = message.into();
        let timestamp = (self.store.now)();

        self.store
            .apply_and_record(TaskPersistenceEvent::MessageAdded {
                execution_id: self.id.clone(),
                timestamp,
                message,
            });
    }

    /// Adds a progress event with non-secret fields.
    pub fn progress(&mut self, fields: impl IntoIterator<Item = (String, String)>) {
        let fields = fields.into_iter().collect();
        let timestamp = (self.store.now)();

        self.store
            .apply_and_record(TaskPersistenceEvent::ProgressAdded {
                execution_id: self.id.clone(),
                timestamp,
                fields,
            });
    }

    /// Adds or updates a compact non-secret result field.
    pub fn set_result(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        let timestamp = (self.store.now)();

        self.store
            .apply_and_record(TaskPersistenceEvent::ResultSet {
                execution_id: self.id.clone(),
                timestamp,
                key,
                value,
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

        if self.store.execution_has_outcome(self.index) {
            self.finished = true;
            return;
        }

        let Some(execution_id) = self.store.execution_id(self.index) else {
            self.finished = true;
            return;
        };
        let timestamp = (self.store.now)();

        self.store
            .apply_and_record(TaskPersistenceEvent::ExecutionFinished {
                execution_id,
                timestamp,
                outcome,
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

fn apply_task_event(
    executions: &mut Vec<TaskExecutionRecord>,
    event: TaskPersistenceEvent,
) -> usize {
    match event {
        TaskPersistenceEvent::ExecutionStarted {
            id,
            task_id,
            component_id,
            timestamp,
        } => {
            if let Some(index) = find_execution_index(executions, &id) {
                return index;
            }

            let index = executions.len();
            executions.push(TaskExecutionRecord {
                id,
                task_id,
                component_id,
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
            index
        }
        TaskPersistenceEvent::ParameterSet {
            execution_id,
            key,
            value,
            ..
        } => update_execution(executions, &execution_id, |execution| {
            execution.parameters.insert(key, value);
        }),
        TaskPersistenceEvent::MessageAdded {
            execution_id,
            timestamp,
            message,
        } => update_execution(executions, &execution_id, |execution| {
            execution.events.push(TaskExecutionEvent {
                timestamp,
                event_type: TaskExecutionEventType::Message,
                message: Some(message),
                fields: BTreeMap::new(),
            });
        }),
        TaskPersistenceEvent::ProgressAdded {
            execution_id,
            timestamp,
            fields,
        } => update_execution(executions, &execution_id, |execution| {
            execution.events.push(TaskExecutionEvent {
                timestamp,
                event_type: TaskExecutionEventType::Progress,
                message: None,
                fields,
            });
        }),
        TaskPersistenceEvent::ResultSet {
            execution_id,
            key,
            value,
            ..
        } => update_execution(executions, &execution_id, |execution| {
            execution.result.insert(key, value);
        }),
        TaskPersistenceEvent::ExecutionFinished {
            execution_id,
            timestamp,
            outcome,
        } => update_execution(executions, &execution_id, |execution| {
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
        }),
    }
}

fn update_execution(
    executions: &mut [TaskExecutionRecord],
    execution_id: &TaskExecutionId,
    f: impl FnOnce(&mut TaskExecutionRecord),
) -> usize {
    let Some(index) = find_execution_index(executions, execution_id) else {
        return executions.len();
    };

    f(&mut executions[index]);
    index
}

fn find_execution_index(
    executions: &[TaskExecutionRecord],
    execution_id: &TaskExecutionId,
) -> Option<usize> {
    executions
        .iter()
        .position(|execution| &execution.id == execution_id)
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

    use super::super::task_persistence::{
        InMemoryTaskExecutionPersistence, RedbTaskExecutionPersistence, TaskExecutionPersistence,
        TaskPersistenceDurability, TaskPersistenceSink,
    };
    use super::super::task_persistence_event::TaskPersistenceEvent;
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

    #[test]
    fn replays_persisted_task_execution_events() {
        let persistence = Arc::new(InMemoryTaskExecutionPersistence::default());
        persistence
            .record(TaskPersistenceEvent::ExecutionStarted {
                id: "execution-1".into(),
                task_id: "http.request".into(),
                component_id: "api-gateway".into(),
                timestamp: 1_000,
            })
            .unwrap();
        persistence
            .record(TaskPersistenceEvent::ParameterSet {
                execution_id: "execution-1".into(),
                timestamp: 1_001,
                key: "method".to_string(),
                value: "GET".to_string(),
            })
            .unwrap();
        persistence
            .record(TaskPersistenceEvent::ExecutionFinished {
                execution_id: "execution-1".into(),
                timestamp: 1_002,
                outcome: TaskExecutionOutcome::Success,
            })
            .unwrap();
        let store = TaskExecutionStore::with_clock_and_persistence(
            || 2_000,
            TaskPersistenceSink::start(persistence, 16),
        )
        .unwrap();

        let snapshot = store.snapshot(&[], &[], None, None);

        assert_eq!(snapshot.executions.len(), 1);
        assert_eq!(snapshot.executions[0].id, "execution-1");
        assert_eq!(snapshot.executions[0].task_id, "http.request");
        assert_eq!(
            snapshot.executions[0].parameters.get("method"),
            Some(&"GET".to_string())
        );
        assert_eq!(
            snapshot.executions[0].outcome,
            Some(TaskExecutionOutcome::Success)
        );
    }

    #[test]
    fn shutdown_drains_persisted_events_to_redb() {
        let directory = test_directory("store-redb-shutdown");
        let persistence = Arc::new(
            RedbTaskExecutionPersistence::new(
                &directory,
                TaskPersistenceDurability::CommitEveryEvent,
            )
            .unwrap(),
        );
        let store = TaskExecutionStore::with_clock_and_persistence(
            || 1_718_668_800_000,
            TaskPersistenceSink::start(persistence.clone(), 16),
        )
        .unwrap();

        {
            let mut execution = store.begin(TaskId::from("http.request"), "api-gateway".into());
            execution.set_parameter("method", "GET");
            execution.finish_success();
        }
        store.shutdown_persistence().unwrap();

        assert_eq!(persistence.load().unwrap().len(), 3);
        assert!(directory.join("2024-06-18.redb").exists());

        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn counts_dropped_persistence_events() {
        let store = TaskExecutionStore::with_clock_and_persistence(
            || 1_000,
            TaskPersistenceSink::start(Arc::new(SlowPersistence), 0),
        )
        .unwrap();

        for index in 0..50 {
            let mut execution =
                store.begin(TaskId::from(format!("task-{index}")), "api-gateway".into());
            execution.finish_success();
        }

        assert!(store.dropped_persistence_events() > 0);
        store.shutdown_persistence().unwrap();
    }

    struct SlowPersistence;

    impl TaskExecutionPersistence for SlowPersistence {
        fn record(&self, _event: TaskPersistenceEvent) -> Result<(), crate::TaskPersistenceError> {
            std::thread::sleep(std::time::Duration::from_millis(25));
            Ok(())
        }

        fn load(&self) -> Result<Vec<TaskPersistenceEvent>, crate::TaskPersistenceError> {
            Ok(Vec::new())
        }

        fn flush(&self) -> Result<(), crate::TaskPersistenceError> {
            Ok(())
        }
    }

    fn test_directory(name: &str) -> std::path::PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "cutaway-{name}-{}",
            crate::IdString::generate().as_str()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        directory
    }
}
