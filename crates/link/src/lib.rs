//! The crownlink session of CrownOS Phone. It keeps one connection to the
//! daemon, reconnects with backoff, turns the window's [`LinkCommand`]s into
//! IPC requests that run side by side, and reports their answers and the
//! daemon's events as [`LinkEvent`]s.
//!
//! [`LinkCommand`]: crownos_myphone_core::bridge::link::LinkCommand
//! [`LinkEvent`]: crownos_myphone_core::bridge::link::LinkEvent

pub mod convert;
pub mod error;
mod job;
mod phones;
mod plan;
mod session;
mod subscribe;

pub use error::LinkError;
pub use session::{run, run_in, watch_devices};
