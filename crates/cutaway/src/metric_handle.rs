/// Opaque handle used to update a registered metric value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricHandle {
    pub(crate) store_id: u64,
    pub(crate) index: usize,
}

impl MetricHandle {
    pub(crate) fn new(store_id: u64, index: usize) -> Self {
        Self { store_id, index }
    }
}
