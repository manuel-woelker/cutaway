//! Core library crate for Cutaway.

mod api_error;
mod api_request;
mod api_response;
mod component;
mod component_dependency;
mod component_id;
mod component_inventory;
mod component_layout_hints;
mod component_metrics;
mod get_component_inventory_request;
mod handler;
mod http_request;
mod http_result;
mod id_string;
mod init;
pub mod registry;
#[cfg(feature = "server")]
mod server;

pub use component_id::ComponentId;
pub use handler::Handler;
pub use http_request::HttpRequest;
pub use http_result::HttpResult;
pub use id_string::IdString;
pub use init::{Cutaway, CutawayBuilder, CutawayInitError, init};
#[cfg(feature = "server")]
pub use server::{CutawayServer, CutawayServerError};
