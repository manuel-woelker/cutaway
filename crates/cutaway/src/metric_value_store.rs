use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::{RwLock, RwLockWriteGuard};

use crate::{ComponentId, MetricHandle, MetricId, MetricSample, MetricSnapshot};

static NEXT_STORE_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
pub(crate) struct MetricValueStore {
    store_id: u64,
    inner: Arc<RwLock<Vec<MetricValueSlot>>>,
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
        Self {
            store_id: NEXT_STORE_ID.fetch_add(1, Ordering::Relaxed),
            inner: Arc::new(RwLock::new(Vec::new())),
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

    pub(crate) fn update(&self) -> MetricsUpdate<'_> {
        MetricsUpdate {
            store_id: self.store_id,
            slots: self.inner.write(),
            now: Arc::clone(&self.now),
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

/// Short-lived guard for batching metric value updates under one lock.
#[must_use = "dropping the metrics update guard immediately performs no updates"]
pub struct MetricsUpdate<'a> {
    store_id: u64,
    slots: RwLockWriteGuard<'a, Vec<MetricValueSlot>>,
    now: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl MetricsUpdate<'_> {
    /// Sets the current value for a metric and records the update timestamp.
    pub fn set(&mut self, handle: &MetricHandle, value: f64) {
        if handle.store_id != self.store_id {
            return;
        }

        let Some(slot) = self.slots.get_mut(handle.index) else {
            return;
        };

        slot.value = Some(value);
        slot.updated_at = Some((self.now)());
    }

    /// Marks the metric value as currently unavailable.
    pub fn clear(&mut self, handle: &MetricHandle) {
        if handle.store_id != self.store_id {
            return;
        }

        let Some(slot) = self.slots.get_mut(handle.index) else {
            return;
        };

        slot.value = None;
        slot.updated_at = None;
    }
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

    use super::{MetricValueRef, MetricValueStore};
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

        let snapshot = store.snapshot(&[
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
        ]);

        assert_eq!(snapshot.generated_at, 1001);
        assert_eq!(snapshot.values[0].value, 1200.0);
        assert_eq!(snapshot.values[0].updated_at, 1000);
        assert_eq!(snapshot.values[1].value, 18.0);
        assert_eq!(snapshot.values[1].updated_at, 1001);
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
}
