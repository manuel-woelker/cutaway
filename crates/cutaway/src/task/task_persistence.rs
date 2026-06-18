use std::fmt::{Debug, Display, Formatter};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use parking_lot::{Mutex, RwLock};
use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};

use crate::task::TaskPersistenceEvent;

const TASK_PERSISTENCE_QUEUE_CAPACITY: usize = 1024;
const PERSISTENCE_IDLE_FLUSH_INTERVAL: Duration = Duration::from_millis(100);
const REDB_EVENTS: TableDefinition<&str, &[u8]> = TableDefinition::new("events");
const REDB_METADATA: TableDefinition<&str, &str> = TableDefinition::new("metadata");
const REDB_SCHEMA_VERSION_KEY: &str = "schemaVersion";
const REDB_SCHEMA_VERSION: &str = "1";

/// Configuration for task execution persistence.
#[derive(Clone)]
pub struct TaskPersistenceConfig {
    backend: TaskPersistenceBackend,
    channel_capacity: usize,
    durability: TaskPersistenceDurability,
}

impl Debug for TaskPersistenceConfig {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TaskPersistenceConfig")
            .field("backend", &self.backend)
            .field("channel_capacity", &self.channel_capacity)
            .field("durability", &self.durability)
            .finish()
    }
}

impl TaskPersistenceConfig {
    /// Stores task execution events in memory only.
    pub fn in_memory() -> Self {
        Self {
            backend: TaskPersistenceBackend::InMemory,
            channel_capacity: TASK_PERSISTENCE_QUEUE_CAPACITY,
            durability: TaskPersistenceDurability::CommitEveryEvent,
        }
    }

    /// Stores task execution events in daily redb shards under `directory`.
    pub fn disk(directory: impl Into<PathBuf>) -> Self {
        Self {
            backend: TaskPersistenceBackend::Redb {
                directory: directory.into(),
            },
            channel_capacity: TASK_PERSISTENCE_QUEUE_CAPACITY,
            durability: TaskPersistenceDurability::CommitEveryEvent,
        }
    }

    /// Stores task execution events using a custom persistence backend.
    pub fn custom(persistence: impl TaskExecutionPersistence) -> Self {
        Self::custom_shared(Arc::new(persistence))
    }

    /// Stores task execution events using a shared custom persistence backend.
    pub fn custom_shared(persistence: Arc<dyn TaskExecutionPersistence>) -> Self {
        Self {
            backend: TaskPersistenceBackend::Custom(persistence),
            channel_capacity: TASK_PERSISTENCE_QUEUE_CAPACITY,
            durability: TaskPersistenceDurability::CommitEveryEvent,
        }
    }

    /// Sets the bounded queue capacity used to hand events to the persistence worker.
    pub fn channel_capacity(mut self, channel_capacity: usize) -> Self {
        self.channel_capacity = channel_capacity;
        self
    }

    /// Sets the disk durability behavior.
    pub fn durability(mut self, durability: TaskPersistenceDurability) -> Self {
        self.durability = durability;
        self
    }

    pub(crate) fn into_persistence(
        self,
    ) -> Result<(Arc<dyn TaskExecutionPersistence>, usize), TaskPersistenceError> {
        let persistence: Arc<dyn TaskExecutionPersistence> = match self.backend {
            TaskPersistenceBackend::InMemory => {
                Arc::new(InMemoryTaskExecutionPersistence::default())
            }
            TaskPersistenceBackend::Redb { directory } => Arc::new(
                RedbTaskExecutionPersistence::new(directory, self.durability)?,
            ),
            TaskPersistenceBackend::Custom(persistence) => persistence,
        };

        Ok((persistence, self.channel_capacity))
    }
}

impl Default for TaskPersistenceConfig {
    fn default() -> Self {
        Self::in_memory()
    }
}

#[derive(Clone)]
enum TaskPersistenceBackend {
    InMemory,
    Redb { directory: PathBuf },
    Custom(Arc<dyn TaskExecutionPersistence>),
}

impl Debug for TaskPersistenceBackend {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InMemory => f.write_str("InMemory"),
            Self::Redb { directory } => f
                .debug_struct("Redb")
                .field("directory", directory)
                .finish(),
            Self::Custom(_) => f.write_str("Custom"),
        }
    }
}

/// Durability policy for task execution persistence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskPersistenceDurability {
    /// Commit each event before the persistence worker accepts the next event.
    CommitEveryEvent,
}

/// Errors returned by task execution persistence.
#[derive(Debug)]
pub enum TaskPersistenceError {
    /// Filesystem access failed.
    Io(std::io::Error),

    /// The redb database operation failed.
    Redb(String),

    /// A persisted event payload could not be serialized or deserialized.
    Serialize(serde_json::Error),

    /// A persistence worker failed unexpectedly.
    WorkerPanicked,
}

impl Display for TaskPersistenceError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "task persistence I/O failed: {error}"),
            Self::Redb(error) => write!(f, "task persistence redb operation failed: {error}"),
            Self::Serialize(error) => write!(f, "task persistence serialization failed: {error}"),
            Self::WorkerPanicked => write!(f, "task persistence worker panicked"),
        }
    }
}

impl std::error::Error for TaskPersistenceError {}

impl From<std::io::Error> for TaskPersistenceError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<serde_json::Error> for TaskPersistenceError {
    fn from(value: serde_json::Error) -> Self {
        Self::Serialize(value)
    }
}

pub trait TaskExecutionPersistence: Send + Sync + 'static {
    /// Records one task execution persistence event.
    fn record(&self, event: TaskPersistenceEvent) -> Result<(), TaskPersistenceError>;

    /// Loads all persisted task execution events in replay order.
    fn load(&self) -> Result<Vec<TaskPersistenceEvent>, TaskPersistenceError>;

    /// Flushes or commits pending persistence work.
    fn flush(&self) -> Result<(), TaskPersistenceError>;
}

/// In-memory task execution event persistence.
#[derive(Debug, Default)]
pub struct InMemoryTaskExecutionPersistence {
    events: RwLock<Vec<TaskPersistenceEvent>>,
}

impl InMemoryTaskExecutionPersistence {
    #[cfg(test)]
    pub(crate) fn events(&self) -> Vec<TaskPersistenceEvent> {
        self.events.read().clone()
    }
}

impl TaskExecutionPersistence for InMemoryTaskExecutionPersistence {
    fn record(&self, event: TaskPersistenceEvent) -> Result<(), TaskPersistenceError> {
        self.events.write().push(event);
        Ok(())
    }

    fn load(&self) -> Result<Vec<TaskPersistenceEvent>, TaskPersistenceError> {
        Ok(self.events.read().clone())
    }

    fn flush(&self) -> Result<(), TaskPersistenceError> {
        Ok(())
    }
}

/// redb-backed task execution event persistence.
pub struct RedbTaskExecutionPersistence {
    directory: PathBuf,
    durability: TaskPersistenceDurability,
    sequence: AtomicU64,
}

impl std::fmt::Debug for RedbTaskExecutionPersistence {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RedbTaskExecutionPersistence")
            .field("directory", &self.directory)
            .field("durability", &self.durability)
            .finish_non_exhaustive()
    }
}

impl RedbTaskExecutionPersistence {
    /// Creates a redb-backed task execution persistence store.
    pub fn new(
        directory: impl Into<PathBuf>,
        durability: TaskPersistenceDurability,
    ) -> Result<Self, TaskPersistenceError> {
        let directory = directory.into();
        fs::create_dir_all(&directory)?;

        Ok(Self {
            directory,
            durability,
            sequence: AtomicU64::new(0),
        })
    }

    fn record_in_shard(
        &self,
        path: &Path,
        event: TaskPersistenceEvent,
    ) -> Result<(), TaskPersistenceError> {
        let database = Database::create(path).map_err(redb_error)?;
        let serialized = serde_json::to_vec(&event)?;
        let key = format!(
            "{:020}-{:020}",
            event.timestamp(),
            self.sequence.fetch_add(1, Ordering::Relaxed)
        );
        let write = database.begin_write().map_err(redb_error)?;

        {
            let mut metadata = write.open_table(REDB_METADATA).map_err(redb_error)?;
            metadata
                .insert(REDB_SCHEMA_VERSION_KEY, REDB_SCHEMA_VERSION)
                .map_err(redb_error)?;

            let mut table = write.open_table(REDB_EVENTS).map_err(redb_error)?;
            table
                .insert(key.as_str(), serialized.as_slice())
                .map_err(redb_error)?;
        }

        match self.durability {
            TaskPersistenceDurability::CommitEveryEvent => {
                write.commit().map_err(redb_error)?;
            }
        }

        Ok(())
    }

    fn load_shard(path: &Path) -> Result<Vec<TaskPersistenceEvent>, TaskPersistenceError> {
        let database = Database::open(path).map_err(redb_error)?;
        let read = database.begin_read().map_err(redb_error)?;
        let metadata = read.open_table(REDB_METADATA).map_err(redb_error)?;
        let schema_version = metadata
            .get(REDB_SCHEMA_VERSION_KEY)
            .map_err(redb_error)?
            .ok_or_else(|| {
                TaskPersistenceError::Redb("missing task persistence schema version".to_string())
            })?;

        if schema_version.value() != REDB_SCHEMA_VERSION {
            return Err(TaskPersistenceError::Redb(format!(
                "unsupported task persistence schema version: {}",
                schema_version.value()
            )));
        }

        let table = read.open_table(REDB_EVENTS).map_err(redb_error)?;
        let mut events = Vec::new();

        for row in table.iter().map_err(redb_error)? {
            let (_key, value) = row.map_err(redb_error)?;
            events.push(serde_json::from_slice(value.value())?);
        }

        Ok(events)
    }
}

impl TaskExecutionPersistence for RedbTaskExecutionPersistence {
    fn record(&self, event: TaskPersistenceEvent) -> Result<(), TaskPersistenceError> {
        fs::create_dir_all(&self.directory)?;
        self.record_in_shard(
            &self.directory.join(shard_file_name(event.timestamp())),
            event,
        )
    }

    fn load(&self) -> Result<Vec<TaskPersistenceEvent>, TaskPersistenceError> {
        let mut shards = fs::read_dir(&self.directory)?
            .filter_map(|entry| match entry {
                Ok(entry) => {
                    let path = entry.path();
                    path.extension()
                        .is_some_and(|extension| extension == "redb")
                        .then_some(path)
                }
                Err(_) => None,
            })
            .collect::<Vec<_>>();
        shards.sort();

        let mut events = Vec::new();
        for shard in shards {
            events.extend(Self::load_shard(&shard)?);
        }

        Ok(events)
    }

    fn flush(&self) -> Result<(), TaskPersistenceError> {
        Ok(())
    }
}

pub(crate) struct TaskPersistenceSink {
    persistence: Arc<dyn TaskExecutionPersistence>,
    inner: Arc<TaskPersistenceWorker>,
}

impl Clone for TaskPersistenceSink {
    fn clone(&self) -> Self {
        Self {
            persistence: Arc::clone(&self.persistence),
            inner: Arc::clone(&self.inner),
        }
    }
}

impl std::fmt::Debug for TaskPersistenceSink {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TaskPersistenceSink")
            .field("dropped_events", &self.dropped_events())
            .finish_non_exhaustive()
    }
}

impl TaskPersistenceSink {
    pub(crate) fn start(
        persistence: Arc<dyn TaskExecutionPersistence>,
        channel_capacity: usize,
    ) -> Self {
        Self {
            inner: Arc::new(TaskPersistenceWorker::start(
                Arc::clone(&persistence),
                channel_capacity,
            )),
            persistence,
        }
    }

    pub(crate) fn in_memory() -> Self {
        Self::start(
            Arc::new(InMemoryTaskExecutionPersistence::default()),
            TASK_PERSISTENCE_QUEUE_CAPACITY,
        )
    }

    pub(crate) fn load(&self) -> Result<Vec<TaskPersistenceEvent>, TaskPersistenceError> {
        self.persistence.load()
    }

    pub(crate) fn record(&self, event: TaskPersistenceEvent) {
        let Some(sender) = self.inner.sender.lock().clone() else {
            return;
        };

        match sender.try_send(event) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                self.inner.dropped_events.fetch_add(1, Ordering::Relaxed);
            }
            Err(TrySendError::Disconnected(_)) => {}
        }
    }

    pub(crate) fn dropped_events(&self) -> u64 {
        self.inner.dropped_events.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn shutdown(&self) -> Result<(), TaskPersistenceError> {
        self.inner.shutdown()
    }
}

struct TaskPersistenceWorker {
    sender: Mutex<Option<SyncSender<TaskPersistenceEvent>>>,
    dropped_events: AtomicU64,
    thread: Mutex<Option<JoinHandle<Result<(), TaskPersistenceError>>>>,
}

impl TaskPersistenceWorker {
    fn start(persistence: Arc<dyn TaskExecutionPersistence>, channel_capacity: usize) -> Self {
        let (sender, pending_events) = sync_channel(channel_capacity);
        let thread = thread::spawn(move || {
            loop {
                match pending_events.recv_timeout(PERSISTENCE_IDLE_FLUSH_INTERVAL) {
                    Ok(event) => persistence.record(event)?,
                    Err(RecvTimeoutError::Timeout) => persistence.flush()?,
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }

            while let Ok(event) = pending_events.try_recv() {
                persistence.record(event)?;
            }
            persistence.flush()
        });

        Self {
            sender: Mutex::new(Some(sender)),
            dropped_events: AtomicU64::new(0),
            thread: Mutex::new(Some(thread)),
        }
    }

    fn shutdown(&self) -> Result<(), TaskPersistenceError> {
        self.sender.lock().take();

        let Some(thread) = self.thread.lock().take() else {
            return Ok(());
        };

        thread
            .join()
            .map_err(|_| TaskPersistenceError::WorkerPanicked)?
    }
}

impl Drop for TaskPersistenceWorker {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

fn redb_error(error: impl Display) -> TaskPersistenceError {
    TaskPersistenceError::Redb(error.to_string())
}

fn shard_file_name(timestamp_millis: u64) -> String {
    let days_since_epoch = timestamp_millis / 86_400_000;
    let (year, month, day) = civil_from_days(days_since_epoch as i64);

    format!("{year:04}-{month:02}-{day:02}.redb")
}

fn civil_from_days(days_since_epoch: i64) -> (i32, u32, u32) {
    let days = days_since_epoch + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };

    year += if month <= 2 { 1 } else { 0 };

    (year as i32, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::Duration;

    use redb::{Database, TableDefinition};

    use super::{
        InMemoryTaskExecutionPersistence, REDB_METADATA, REDB_SCHEMA_VERSION,
        REDB_SCHEMA_VERSION_KEY, RedbTaskExecutionPersistence, TaskExecutionPersistence,
        TaskPersistenceDurability, TaskPersistenceError, TaskPersistenceEvent, TaskPersistenceSink,
        shard_file_name,
    };
    use crate::TaskExecutionOutcome;

    #[test]
    fn in_memory_persistence_records_events() {
        let persistence = InMemoryTaskExecutionPersistence::default();
        let event = TaskPersistenceEvent::ExecutionStarted {
            id: "execution-1".into(),
            task_id: "http.request".into(),
            component_id: "api-gateway".into(),
            timestamp: 1_000,
        };

        persistence.record(event.clone()).unwrap();

        assert_eq!(persistence.events(), vec![event]);
        assert_eq!(persistence.load().unwrap().len(), 1);
    }

    #[test]
    fn redb_persistence_shards_by_utc_day_and_replays_in_order() {
        let directory = test_directory("redb-replay");
        let persistence = RedbTaskExecutionPersistence::new(
            &directory,
            TaskPersistenceDurability::CommitEveryEvent,
        )
        .unwrap();
        let start = TaskPersistenceEvent::ExecutionStarted {
            id: "execution-1".into(),
            task_id: "http.request".into(),
            component_id: "api-gateway".into(),
            timestamp: 1_718_668_800_000,
        };
        let finish = TaskPersistenceEvent::ExecutionFinished {
            execution_id: "execution-1".into(),
            timestamp: 1_718_668_801_000,
            outcome: TaskExecutionOutcome::Success,
        };

        persistence.record(start.clone()).unwrap();
        persistence.record(finish.clone()).unwrap();

        assert!(directory.join("2024-06-18.redb").exists());
        assert_eq!(persistence.load().unwrap(), vec![start, finish]);

        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn redb_persistence_reports_missing_event_table() {
        let directory = test_directory("redb-missing-table");
        let shard = directory.join("2024-06-18.redb");
        let _database = Database::create(&shard).unwrap();
        drop(_database);
        let persistence = RedbTaskExecutionPersistence::new(
            &directory,
            TaskPersistenceDurability::CommitEveryEvent,
        )
        .unwrap();

        assert!(matches!(
            persistence.load(),
            Err(TaskPersistenceError::Redb(_))
        ));

        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn redb_persistence_reports_invalid_event_payloads() {
        let directory = test_directory("redb-invalid-payload");
        let shard = directory.join("2024-06-18.redb");
        let database = Database::create(&shard).unwrap();
        let write = database.begin_write().unwrap();
        {
            let mut metadata = write.open_table(REDB_METADATA).unwrap();
            metadata
                .insert(REDB_SCHEMA_VERSION_KEY, REDB_SCHEMA_VERSION)
                .unwrap();

            let mut table = write
                .open_table(TableDefinition::<&str, &[u8]>::new("events"))
                .unwrap();
            table
                .insert("00000000000000000001", &[255_u8].as_slice())
                .unwrap();
        }
        write.commit().unwrap();
        drop(database);
        let persistence = RedbTaskExecutionPersistence::new(
            &directory,
            TaskPersistenceDurability::CommitEveryEvent,
        )
        .unwrap();

        assert!(matches!(
            persistence.load(),
            Err(TaskPersistenceError::Serialize(_))
        ));

        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn redb_persistence_reports_incompatible_schema_versions() {
        let directory = test_directory("redb-incompatible-schema");
        let shard = directory.join("2024-06-18.redb");
        let database = Database::create(&shard).unwrap();
        let write = database.begin_write().unwrap();
        {
            let mut metadata = write.open_table(REDB_METADATA).unwrap();
            metadata.insert(REDB_SCHEMA_VERSION_KEY, "999").unwrap();
            let _events = write.open_table(TableDefinition::<&str, &[u8]>::new("events"));
        }
        write.commit().unwrap();
        drop(database);
        let persistence = RedbTaskExecutionPersistence::new(
            &directory,
            TaskPersistenceDurability::CommitEveryEvent,
        )
        .unwrap();

        assert!(matches!(
            persistence.load(),
            Err(TaskPersistenceError::Redb(_))
        ));

        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn persistence_sink_counts_dropped_events_when_queue_is_full() {
        let persistence = std::sync::Arc::new(SlowPersistence::default());
        let sink = TaskPersistenceSink::start(persistence, 0);

        for index in 0..50 {
            sink.record(TaskPersistenceEvent::ExecutionStarted {
                id: format!("execution-{index}").into(),
                task_id: "http.request".into(),
                component_id: "api-gateway".into(),
                timestamp: 1_000 + index,
            });
        }

        assert!(sink.dropped_events() > 0);
        sink.shutdown().unwrap();
    }

    #[test]
    fn shard_names_use_utc_days() {
        assert_eq!(shard_file_name(0), "1970-01-01.redb");
        assert_eq!(shard_file_name(86_400_000), "1970-01-02.redb");
        assert_eq!(shard_file_name(1_718_668_800_000), "2024-06-18.redb");
    }

    #[derive(Default)]
    struct SlowPersistence {
        events: Mutex<Vec<TaskPersistenceEvent>>,
    }

    impl TaskExecutionPersistence for SlowPersistence {
        fn record(&self, event: TaskPersistenceEvent) -> Result<(), TaskPersistenceError> {
            std::thread::sleep(Duration::from_millis(25));
            self.events.lock().unwrap().push(event);
            Ok(())
        }

        fn load(&self) -> Result<Vec<TaskPersistenceEvent>, TaskPersistenceError> {
            Ok(self.events.lock().unwrap().clone())
        }

        fn flush(&self) -> Result<(), TaskPersistenceError> {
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
