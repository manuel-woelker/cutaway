use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use parking_lot::{Mutex, RwLock};

use crate::{ComponentId, MetricHandle, MetricId, MetricSample, MetricSnapshot};

static NEXT_STORE_ID: AtomicU64 = AtomicU64::new(1);
const METRIC_UPDATE_QUEUE_CAPACITY: usize = 1024;
const DROPPED_METRIC_REFRESH_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Clone)]
pub(crate) struct MetricValueStore {
    store_id: u64,
    inner: Arc<RwLock<Vec<MetricValueSlot>>>,
    worker: Arc<MetricValueWorker>,
    dropped_events: Arc<AtomicU64>,
    now: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl std::fmt::Debug for MetricValueStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MetricValueStore")
            .field("store_id", &self.store_id)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Default)]
struct MetricValueSlot {
    value: Option<f64>,
    updated_at: Option<u64>,
}

impl Default for MetricValueStore {
    fn default() -> Self {
        Self::new(system_time_epoch_millis)
    }
}

impl MetricValueStore {
    fn new(now: impl Fn() -> u64 + Send + Sync + 'static) -> Self {
        Self::with_capacity(now, METRIC_UPDATE_QUEUE_CAPACITY)
    }

    fn with_capacity(
        now: impl Fn() -> u64 + Send + Sync + 'static,
        metric_update_queue_capacity: usize,
    ) -> Self {
        let store_id = NEXT_STORE_ID.fetch_add(1, Ordering::Relaxed);
        let inner = Arc::new(RwLock::new(Vec::new()));
        let dropped_events = Arc::new(AtomicU64::new(0));
        let now: Arc<dyn Fn() -> u64 + Send + Sync> = Arc::new(now);
        let worker = Arc::new(MetricValueWorker::start(
            store_id,
            Arc::clone(&inner),
            Arc::clone(&dropped_events),
            Arc::clone(&now),
            metric_update_queue_capacity,
        ));

        Self {
            store_id,
            inner,
            worker,
            dropped_events,
            now,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_clock(now: impl Fn() -> u64 + Send + Sync + 'static) -> Self {
        Self::new(now)
    }

    #[cfg(test)]
    pub(crate) fn with_clock_and_capacity(
        now: impl Fn() -> u64 + Send + Sync + 'static,
        metric_update_queue_capacity: usize,
    ) -> Self {
        Self::with_capacity(now, metric_update_queue_capacity)
    }

    pub(crate) fn allocate(&self) -> MetricHandle {
        let mut slots = self.inner.write();
        let index = slots.len();

        slots.push(MetricValueSlot::default());

        MetricHandle::new(self.store_id, index)
    }

    pub(crate) fn set_dropped_metric_events_metric(&self, handle: MetricHandle) {
        self.worker.set_dropped_events_metric(handle);
    }

    #[cfg(test)]
    pub(crate) fn dropped_metric_events(&self) -> u64 {
        self.dropped_events.load(Ordering::Relaxed)
    }

    pub(crate) fn update(&self) -> MetricsUpdate {
        MetricsUpdate {
            store_id: self.store_id,
            updates: self.worker.sender(),
            dropped_events: Arc::clone(&self.dropped_events),
            now: Arc::clone(&self.now),
            operations: Vec::new(),
        }
    }

    pub(crate) fn snapshot(&self, refs: &[MetricValueRef]) -> MetricSnapshot {
        let generated_at = (self.now)();
        let slots = self.inner.read();

        let values = refs
            .iter()
            .filter_map(|metric| {
                let slot = slots.get(metric.handle.index)?;
                let value = slot.value?;
                let updated_at = slot.updated_at?;

                Some(MetricSample {
                    metric_id: metric.metric_id.clone(),
                    component_id: metric.component_id.clone(),
                    value,
                    updated_at,
                })
            })
            .collect();

        MetricSnapshot {
            generated_at,
            values,
        }
    }
}

struct MetricValueWorker {
    updates: Mutex<Option<SyncSender<MetricValueEvent>>>,
    dropped_events_metric: Arc<Mutex<Option<MetricHandle>>>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl MetricValueWorker {
    fn start(
        store_id: u64,
        inner: Arc<RwLock<Vec<MetricValueSlot>>>,
        dropped_events: Arc<AtomicU64>,
        now: Arc<dyn Fn() -> u64 + Send + Sync>,
        metric_update_queue_capacity: usize,
    ) -> Self {
        let dropped_events_metric = Arc::new(Mutex::new(None));
        let worker_dropped_events_metric = Arc::clone(&dropped_events_metric);
        let (updates, pending_updates) = sync_channel(metric_update_queue_capacity);
        let thread = thread::spawn(move || {
            loop {
                match pending_updates.recv_timeout(DROPPED_METRIC_REFRESH_INTERVAL) {
                    Ok(event) => {
                        apply_metric_value_event(store_id, &inner, event);
                        update_dropped_events_metric(
                            store_id,
                            &inner,
                            &worker_dropped_events_metric,
                            dropped_events.load(Ordering::Relaxed),
                            (now)(),
                        );
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        update_dropped_events_metric(
                            store_id,
                            &inner,
                            &worker_dropped_events_metric,
                            dropped_events.load(Ordering::Relaxed),
                            (now)(),
                        );
                    }
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        });

        Self {
            updates: Mutex::new(Some(updates)),
            dropped_events_metric,
            thread: Mutex::new(Some(thread)),
        }
    }

    fn sender(&self) -> Option<SyncSender<MetricValueEvent>> {
        self.updates.lock().clone()
    }

    fn set_dropped_events_metric(&self, handle: MetricHandle) {
        *self.dropped_events_metric.lock() = Some(handle);
    }
}

impl Drop for MetricValueWorker {
    fn drop(&mut self) {
        self.updates.lock().take();

        if let Some(thread) = self.thread.lock().take() {
            let _ = thread.join();
        }
    }
}

fn apply_metric_value_event(
    store_id: u64,
    inner: &RwLock<Vec<MetricValueSlot>>,
    event: MetricValueEvent,
) {
    if event.store_id != store_id {
        return;
    }

    let mut slots = inner.write();

    for operation in event.operations {
        let Some(slot) = slots.get_mut(operation.index) else {
            continue;
        };

        match operation.value {
            Some(value) => {
                slot.value = Some(value);
                slot.updated_at = Some(operation.updated_at);
            }
            None => {
                slot.value = None;
                slot.updated_at = None;
            }
        }
    }
}

fn update_dropped_events_metric(
    store_id: u64,
    inner: &RwLock<Vec<MetricValueSlot>>,
    dropped_events_metric: &Mutex<Option<MetricHandle>>,
    dropped_events: u64,
    updated_at: u64,
) {
    let Some(handle) = dropped_events_metric.lock().clone() else {
        return;
    };

    if handle.store_id != store_id {
        return;
    }

    let mut slots = inner.write();
    let Some(slot) = slots.get_mut(handle.index) else {
        return;
    };

    slot.value = Some(dropped_events as f64);
    slot.updated_at = Some(updated_at);
}

/// Short-lived guard for batching metric value updates.
#[must_use = "dropping the metrics update guard immediately performs no updates"]
pub struct MetricsUpdate {
    store_id: u64,
    updates: Option<SyncSender<MetricValueEvent>>,
    dropped_events: Arc<AtomicU64>,
    now: Arc<dyn Fn() -> u64 + Send + Sync>,
    operations: Vec<MetricValueOperation>,
}

impl MetricsUpdate {
    /// Sets the current value for a metric and records the update timestamp.
    pub fn set(&mut self, handle: &MetricHandle, value: f64) {
        if handle.store_id != self.store_id {
            return;
        }

        self.operations.push(MetricValueOperation {
            index: handle.index,
            value: Some(value),
            updated_at: (self.now)(),
        });
    }

    /// Marks the metric value as currently unavailable.
    pub fn clear(&mut self, handle: &MetricHandle) {
        if handle.store_id != self.store_id {
            return;
        }

        self.operations.push(MetricValueOperation {
            index: handle.index,
            value: None,
            updated_at: (self.now)(),
        });
    }
}

impl Drop for MetricsUpdate {
    fn drop(&mut self) {
        if self.operations.is_empty() {
            return;
        }

        let event = MetricValueEvent {
            store_id: self.store_id,
            operations: std::mem::take(&mut self.operations),
        };

        if let Some(updates) = self.updates.as_ref() {
            match updates.try_send(event) {
                Ok(()) => {}
                Err(TrySendError::Full(_)) => {
                    self.dropped_events.fetch_add(1, Ordering::Relaxed);
                }
                Err(TrySendError::Disconnected(_)) => {}
            }
        }
    }
}

#[derive(Debug)]
struct MetricValueEvent {
    store_id: u64,
    operations: Vec<MetricValueOperation>,
}

#[derive(Debug)]
struct MetricValueOperation {
    index: usize,
    value: Option<f64>,
    updated_at: u64,
}

#[derive(Clone)]
pub(crate) struct MetricValueRef {
    pub(crate) metric_id: MetricId,
    pub(crate) component_id: ComponentId,
    pub(crate) handle: MetricHandle,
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
    use std::thread;
    use std::time::{Duration, Instant};

    use super::{MetricValueRef, MetricValueStore};
    use crate::MetricSnapshot;
    use crate::{ComponentId, MetricId};

    #[test]
    fn updates_several_values_under_one_guard() {
        let now = Arc::new(AtomicU64::new(1000));
        let store = {
            let now = Arc::clone(&now);
            MetricValueStore::with_clock(move || now.load(Ordering::Relaxed))
        };
        let requests = store.allocate();
        let latency = store.allocate();

        {
            let mut update = store.update();
            update.set(&requests, 1200.0);
            now.store(1001, Ordering::Relaxed);
            update.set(&latency, 18.0);
        }

        let refs = [
            MetricValueRef {
                metric_id: MetricId::from("requests"),
                component_id: ComponentId::from("api"),
                handle: requests,
            },
            MetricValueRef {
                metric_id: MetricId::from("latency"),
                component_id: ComponentId::from("api"),
                handle: latency,
            },
        ];
        let snapshot = wait_for_snapshot(&store, &refs, |snapshot| snapshot.values.len() == 2);

        assert_eq!(snapshot.generated_at, 1001);
        assert_eq!(snapshot.values[0].value, 1200.0);
        assert_eq!(snapshot.values[0].updated_at, 1000);
        assert_eq!(snapshot.values[1].value, 18.0);
        assert_eq!(snapshot.values[1].updated_at, 1001);
    }

    #[test]
    fn applies_updates_only_after_guard_is_dropped() {
        let store = MetricValueStore::with_clock(|| 1000);
        let handle = store.allocate();
        let metric = MetricValueRef {
            metric_id: MetricId::from("requests"),
            component_id: ComponentId::from("api"),
            handle,
        };

        let mut update = store.update();
        update.set(&metric.handle, 1.0);

        assert!(
            store
                .snapshot(std::slice::from_ref(&metric))
                .values
                .is_empty()
        );

        drop(update);

        let snapshot = wait_for_snapshot(&store, &[metric], |snapshot| snapshot.values.len() == 1);

        assert_eq!(snapshot.values[0].value, 1.0);
    }

    #[test]
    fn clear_removes_current_value() {
        let store = MetricValueStore::with_clock(|| 1000);
        let handle = store.allocate();

        {
            let mut update = store.update();
            update.set(&handle, 1.0);
            update.clear(&handle);
        }

        let snapshot = store.snapshot(&[MetricValueRef {
            metric_id: MetricId::from("requests"),
            component_id: ComponentId::from("api"),
            handle,
        }]);

        assert!(snapshot.values.is_empty());
    }

    #[test]
    fn counts_metric_update_events_dropped_by_full_queue() {
        let store = MetricValueStore::with_clock_and_capacity(|| 1000, 0);
        let handle = store.allocate();

        for value in 0..1000 {
            store.update().set(&handle, value as f64);
        }

        assert!(
            store.dropped_metric_events() > 0,
            "expected at least one metric event to be dropped"
        );
    }

    #[test]
    fn worker_updates_dropped_metric_events_without_the_channel() {
        let store = MetricValueStore::with_clock_and_capacity(|| 1000, 0);
        let metric = MetricValueRef {
            metric_id: MetricId::from("cutaway-metrics.events.dropped"),
            component_id: ComponentId::from("cutaway-metrics"),
            handle: store.allocate(),
        };
        let regular_metric = store.allocate();
        store.set_dropped_metric_events_metric(metric.handle.clone());

        for value in 0..1000 {
            store.update().set(&regular_metric, value as f64);
        }

        let snapshot = wait_for_snapshot(&store, &[metric], |snapshot| {
            snapshot
                .values
                .first()
                .is_some_and(|sample| sample.value > 0.0)
        });

        assert!(snapshot.values[0].value > 0.0);
        assert_eq!(snapshot.values[0].updated_at, 1000);
    }

    fn wait_for_snapshot(
        store: &MetricValueStore,
        refs: &[MetricValueRef],
        ready: impl Fn(&MetricSnapshot) -> bool,
    ) -> MetricSnapshot {
        let deadline = Instant::now() + Duration::from_secs(1);

        loop {
            let snapshot = store.snapshot(refs);

            if ready(&snapshot) {
                return snapshot;
            }

            assert!(
                Instant::now() < deadline,
                "metric worker did not apply updates before timeout"
            );

            thread::sleep(Duration::from_millis(1));
        }
    }
}
