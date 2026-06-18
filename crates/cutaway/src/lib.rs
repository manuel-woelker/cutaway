//! Core library crate for Cutaway.

mod api;
mod component;
mod id_string;
mod metric;
pub mod registry;
mod runtime;
mod task;

pub use api::{Handler, HttpRequest, HttpResult};
pub use component::ComponentId;
pub use id_string::IdString;
pub use metric::{
    MetricDefinition, MetricHandle, MetricId, MetricSample, MetricSnapshot, MetricsUpdate,
};
pub use runtime::{Cutaway, CutawayBuilder, CutawayInitError, init};
#[cfg(feature = "server")]
pub use runtime::{CutawayServer, CutawayServerError, CutawayServerRequestMetrics};
pub use task::{
    TaskDefinition, TaskExecutionEvent, TaskExecutionEventType, TaskExecutionId,
    TaskExecutionOutcome, TaskExecutionSnapshot, TaskExecutionSnapshotList, TaskHandle, TaskId,
};
