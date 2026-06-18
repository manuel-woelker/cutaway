//! Core library crate for Cutaway.

mod api_error;
mod api_request;
mod api_response;
mod component;
mod component_dependency;
mod component_id;
mod component_inventory;
mod component_layout_hints;
mod get_component_inventory_request;
mod get_metric_values_request;
mod get_task_executions_request;
mod handler;
mod http_request;
mod http_result;
mod id_string;
mod init;
mod metric_definition;
mod metric_handle;
mod metric_id;
mod metric_snapshot;
mod metric_value_store;
pub mod registry;
#[cfg(feature = "server")]
mod server;
mod task_definition;
mod task_execution;
mod task_execution_id;
mod task_execution_store;
mod task_handle;
mod task_id;

pub use component_id::ComponentId;
pub use handler::Handler;
pub use http_request::HttpRequest;
pub use http_result::HttpResult;
pub use id_string::IdString;
pub use init::{Cutaway, CutawayBuilder, CutawayInitError, init};
pub use metric_definition::MetricDefinition;
pub use metric_handle::MetricHandle;
pub use metric_id::MetricId;
pub use metric_snapshot::{MetricSample, MetricSnapshot};
pub use metric_value_store::MetricsUpdate;
#[cfg(feature = "server")]
pub use server::{CutawayServer, CutawayServerError, CutawayServerRequestMetrics};
pub use task_definition::TaskDefinition;
pub use task_execution::{
    TaskExecutionEvent, TaskExecutionEventType, TaskExecutionOutcome, TaskExecutionSnapshot,
    TaskExecutionSnapshotList,
};
pub use task_execution_id::TaskExecutionId;
pub use task_handle::TaskHandle;
pub use task_id::TaskId;
