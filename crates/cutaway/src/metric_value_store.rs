use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::{Mutex, RwLock};

use crate::{ComponentId, MetricHandle, MetricId, MetricSample, MetricSnapshot};

static NEXT_STORE_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub(crate) struct MetricValueStore {
    store_id: u64,
    inner: Arc<RwLock<Vec<MetricValueSlot>>>,
    worker: Arc<MetricValueWorker>,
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
        let store_id = NEXT_STORE_ID.fetch_add(1, Ordering::Relaxed);
        let inner = Arc::new(RwLock::new(Vec::new()));
        let worker = Arc::new(MetricValueWorker::start(store_id, Arc::clone(&inner)));

        Self {
            store_id,
            inner,
            worker,
            now: Arc::new(now),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_clock(now: impl Fn() -> u64 + Send + Sync + 'static) -> Self {
        Self::new(now)
    }

    pub(crate) fn allocate(&self) -> MetricHandle {
        let mut slots = self.inner.write();
        let index = slots.len();

        slots.push(MetricValueSlot::default());

        MetricHandle::new(self.store_id, index)
    }

    pub(crate) fn update(&self) -> MetricsUpdate {
        MetricsUpdate {
            store_id: self.store_id,
            updates: self.worker.sender(),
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
    updates: Mutex<Option<Sender<MetricValueEvent>>>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl MetricValueWorker {
    fn start(store_id: u64, inner: Arc<RwLock<Vec<MetricValueSlot>>>) -> Self {
        let (updates, pending_updates) = channel();
        let thread = thread::spawn(move || {
            while let Ok(event) = pending_updates.recv() {
                apply_metric_value_event(store_id, &inner, event);
            }
        });

        Self {
            updates: Mutex::new(Some(updates)),
            thread: Mutex::new(Some(thread)),
        }
    }

    fn sender(&self) -> Option<Sender<MetricValueEvent>> {
        self.updates.lock().clone()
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

/// Short-lived guard for batching metric value updates.
#[must_use = "dropping the metrics update guard immediately performs no updates"]
pub struct MetricsUpdate {
    store_id: u64,
    updates: Option<Sender<MetricValueEvent>>,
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
            let _ = updates.send(event);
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
