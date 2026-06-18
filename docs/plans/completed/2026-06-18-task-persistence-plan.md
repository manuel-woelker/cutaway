# What problem are we solving?

Task executions are currently stored only in memory.
That is useful for live inspection, but it loses short-running task history when the process exits and gives no retention boundary other than clearing the whole store.

We need task persistence that records task events as they occur, supports in-memory and on-disk implementations behind a trait, and keeps retrieval ergonomic for the existing HTTP API.
Disk persistence should be sharded per day so old history can be dropped by deleting a shard.

# What should be persisted?

Persist task execution changes as an append-only event stream.
The event stream should be the source of truth for persistence, while snapshots remain a derived read model.

Recommended event shape:

```rust
pub enum TaskPersistenceEvent {
    ExecutionStarted {
        id: TaskExecutionId,
        task_id: TaskId,
        component_id: ComponentId,
        timestamp: u64,
    },
    ParameterSet {
        execution_id: TaskExecutionId,
        timestamp: u64,
        key: String,
        value: String,
    },
    MessageAdded {
        execution_id: TaskExecutionId,
        timestamp: u64,
        message: String,
    },
    ProgressAdded {
        execution_id: TaskExecutionId,
        timestamp: u64,
        fields: BTreeMap<String, String>,
    },
    ResultSet {
        execution_id: TaskExecutionId,
        timestamp: u64,
        key: String,
        value: String,
    },
    ExecutionFinished {
        execution_id: TaskExecutionId,
        timestamp: u64,
        outcome: TaskExecutionOutcome,
    },
}
```

This mirrors the current `TaskExecution` mutation methods and avoids writing whole execution snapshots after every small update.
It also makes crash recovery straightforward: replay events in timestamp order into the in-memory read model.

# What trait should define persistence?

Introduce a small trait in the task module, probably in `task/task_persistence.rs`.
Keep it synchronous from the store's point of view so implementations can be simple.

Recommended first shape:

```rust
pub(crate) trait TaskExecutionPersistence: Send + Sync + 'static {
    fn record(&self, event: TaskPersistenceEvent);
    fn load(&self) -> Result<Vec<TaskPersistenceEvent>, TaskPersistenceError>;
    fn flush(&self) -> Result<(), TaskPersistenceError>;
}
```

The trait should not expose database-specific concepts.
`record` may be lossless or best-effort depending on implementation configuration, but failures must be observable through diagnostics so persistence loss is not silent.

# How should in-memory persistence work?

Create an `InMemoryTaskExecutionPersistence` implementation backed by a `RwLock<Vec<TaskPersistenceEvent>>`.
This gives tests a deterministic backend and keeps current behavior available without requiring disk.

The current `TaskExecutionStore` can continue maintaining its read model, but it should emit persistence events at the same points it mutates execution state.

# How should disk persistence work first?

Use `redb` for the first on-disk implementation.
It gives Cutaway a Rust-native embedded store with transactions, crash safety, and efficient ordered reads without forcing us to design file corruption handling for an ad hoc log format.

Shard by UTC day using one `redb` database file per day:

```text
tasks/
  2026-06-18.redb
  2026-06-19.redb
```

Each shard should contain an append-ordered event table.
Use a monotonic key that preserves event order within the day, for example:

```text
events: u128 -> serialized TaskPersistenceEvent
```

The key can combine the event timestamp and a per-writer sequence counter.
The value should be a compact serde encoding.
JSON is acceptable for the first pass because it keeps stored data inspectable enough during development; `postcard` or `bincode` can be considered later if size becomes a real concern.

For durability, the writer should commit after every event or small configured batch.
The requirement says events should reach the filesystem file buffer cache as soon as possible, so the default should commit promptly.
If `redb` exposes durability controls that allow trading fsync frequency for throughput, keep the default conservative and expose a configuration option later only if benchmarks show task-heavy workloads need it.

# Should task events use an mpsc channel?

Yes.
The task execution hot path should send compact events into a bounded `mpsc` queue, and a background worker should persist them.
This follows the existing metrics update direction and prevents disk I/O from sitting inside task execution methods.

Recommended behavior:

- Use a bounded channel to avoid unbounded memory growth.
- Use `try_send` for task methods that must remain cheap.
- Track dropped task persistence events with an atomic counter if the queue is full.
- Expose the dropped count as Cutaway self-observation later, similar to dropped metric events.
- On runtime shutdown, drain queued events and commit the active shard before the worker exits.

This has an important tradeoff: with `try_send`, persistence is best-effort under sustained overload.
If lossless task persistence is required, add a configuration mode that blocks on send or applies backpressure.

# How should daily sharding behave with redb?

The disk writer should derive the shard database from the event timestamp, not from the current writer time.
That keeps late-arriving events in the correct day shard.

The writer should keep at most one active `redb::Database` per shard in the first implementation.
If events arrive for a different day, commit pending work, drop the current database handle, and open the target shard.
This is simple and should be good enough because most events will land in today's shard.

Loading should:

- list `*.redb` shard files in lexical order
- skip files outside the requested retention window when filtering is added
- open each shard read-only when possible
- iterate the event table in key order
- deserialize each event and replay it into the in-memory read model
- return structured errors for missing tables, incompatible schema versions, or invalid event payloads

Deletion of old history should still be filesystem-based: remove whole day shard files that are outside the retention window.

# What embedded databases are worth considering?

The first implementation should use `redb`.
The workload is naturally append-only, but `redb` gives us ordered iteration, crash-safe commits, and a credible path to indexed reads without introducing a C dependency.

The candidates considered were:

- `redb`: pure Rust embedded key-value store with ACID transactions, MVCC readers, and crash safety by default. This is the preferred backend for task persistence.
- `fjall`: Rust log-structured key-value engine with keyspaces, range/prefix iteration, background maintenance, and explicit persistence modes. It maps well to event-log workloads, but has more moving parts than needed for the first pass.
- `rusqlite`: ergonomic SQLite bindings. SQLite is mature and query-friendly, but adds a C dependency unless bundled, and daily shard deletion would likely mean one database file per day or explicit delete/vacuum behavior.
- `sled`: ergonomic embedded key-value store with transactions and tree keyspaces, but it has been stable at `0.34.7` for a long time and should not be the default choice for new persistence work unless its maintenance status is acceptable.

Recommendation: implement the trait with in-memory and `redb`-on-disk first.
Keep the persistence trait database-agnostic so another embedded database can still be added later if needed.

# How should this integrate with the existing task store?

Refactor `TaskExecutionStore` so each mutation creates one `TaskPersistenceEvent` and applies it to the in-memory read model through one internal path.

Suggested structure:

- `TaskExecutionStore` owns the read model and a `TaskPersistenceSink`.
- `TaskPersistenceSink` owns the channel sender and dropped counter.
- The worker owns the selected persistence implementation.
- `begin`, `set_parameter`, `message`, `progress`, `set_result`, and finish methods build events.
- A new `apply_event` method updates the in-memory `TaskExecutionRecord` state.
- Store initialization loads persisted events and replays them before accepting new executions.

This keeps live UI/API reads fast because they still use the in-memory read model.
Persistence becomes an append stream rather than a lock-heavy secondary snapshot writer.

# What API should users see?

Add builder configuration on `CutawayBuilder` rather than exposing persistence on every task handle.

Possible API:

```rust
let cutaway = cutaway::init()
    .persist_tasks_to_disk("./cutaway-data/tasks")
    .start()?;
```

Optional configuration can follow if needed:

```rust
let cutaway = cutaway::init()
    .with_task_persistence(
        TaskPersistenceConfig::disk("./cutaway-data/tasks")
            .durability(TaskPersistenceDurability::CommitEveryEvent)
            .channel_capacity(4096),
    )
    .start()?;
```

Do not make task user code carry persistence handles around.
Existing `task.begin_execution()` and `task.run_execution(...)` should continue to work unchanged.

# What should be implemented first?

Implement in this order:

1. Add serializable `TaskPersistenceEvent` and replay tests.
2. Add `TaskExecutionPersistence` plus the in-memory implementation.
3. Route `TaskExecutionStore` mutations through event creation and replay.
4. Add the bounded channel sink and background worker.
5. Add `redb` disk persistence with daily shard selection and commit behavior.
6. Add `CutawayBuilder` configuration for task persistence.
7. Add shutdown draining and final commit behavior.
8. Add self-observation for dropped persistence events if the queue can drop events.

# What checklist should guide the implementation?

- [x] Add `TaskPersistenceEvent` with serde support and stable JSON field names.
- [x] Add tests that replay events into the current task snapshot model.
- [x] Add `TaskExecutionPersistence` and `TaskPersistenceError`.
- [x] Implement and test `InMemoryTaskExecutionPersistence`.
- [x] Refactor `TaskExecutionStore` so mutations emit and apply events through one path.
- [x] Add a bounded channel sink for persistence events.
- [x] Add a background worker that drains events continuously.
- [x] Track dropped task persistence events when `try_send` fails.
- [x] Implement `redb` disk persistence sharded by event day.
- [x] Commit the disk writer after each event or configured batch.
- [x] Add strict load behavior for missing tables, incompatible schema versions, and invalid event payloads.
- [x] Add tests for shard selection, append behavior, replay, invalid payloads, and shutdown commit.
- [x] Add `CutawayBuilder` task persistence configuration.
- [x] Keep existing task API methods unchanged for user code.
- [x] Document the durability tradeoff between prompt commits and batched commits.
- [x] Run `cargo fmt --all --check`.
- [x] Run `cargo test --workspace --all-targets --all-features`.
- [x] Run `nao check`.
- [x] Move this plan to `docs/plans/completed` after verification passes.

# What risks should we watch?

- Event loss is possible if we choose bounded `try_send`; make that explicit and observable.
- Committing every event may be too expensive for very high task event volumes; batch commits should be configurable after measuring.
- Replay time grows with retained history; daily shard retention keeps this manageable, and `redb` leaves room for indexed read models later.
- `redb` schema design should stay intentionally small at first; premature secondary indexes would add write cost and migration burden.
- Timezone choice affects shard names. Prefer UTC unless there is a strong product reason to shard by local time.
- Task events may include non-secret parameters and results today, but persistence makes accidental secrets more painful. Documentation should warn users not to record secrets.

# What assumptions are we making?

- The existing task API shape should remain stable.
- The in-memory read model remains the source for live HTTP responses.
- Disk persistence is initially for local process inspection, not cross-process coordination.
- Reaching the filesystem buffer cache promptly means committing the `redb` write transaction promptly; exact fsync behavior should follow `redb` durability guarantees and configuration.
- Daily shards are enough for retention; hour-level sharding is unnecessary for now.

# How should this be verified?

Verification should cover both behavior and failure cases:

- unit tests for event generation from each task mutation method
- unit tests for replaying persisted events into snapshots
- disk tests using temporary directories for daily `redb` shards
- tests for missing tables, incompatible schema versions, and invalid event payloads
- tests that dropped event counters increment when the channel is full
- tests that shutdown drains queued events and commits the active shard
- `cargo fmt --all --check`
- `cargo test --workspace --all-targets --all-features`
- `nao check`

# What sources informed the database recommendation?

- `redb` docs describe it as a pure Rust embedded key-value store with ACID transactions, MVCC, and crash safety by default: <https://docs.rs/redb/latest/redb/>
- `fjall` docs describe a Rust log-structured key-value store with keyspaces, range/prefix iteration, and explicit persistence modes: <https://docs.rs/fjall/latest/fjall/>
- `rusqlite` docs describe it as an ergonomic SQLite wrapper for Rust: <https://docs.rs/rusqlite/latest/rusqlite/>
- `sled` docs describe an embedded `BTreeMap`-like database with atomic operations and transactions: <https://docs.rs/sled/latest/sled/>
