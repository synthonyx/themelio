//! Themelio runtime-tier dispatch and composition.
//!
//! This crate realizes the spine's `Config` seam as a runnable runtime:
//! [`Module`] ties a type to its [`Config`](themelio_foundation::config::Config),
//! [`DispatchAsync`] handles one async operation, [`Context`] lends the wired
//! ports (clock + audit), [`RuntimeBuilder`]/[`Runtime`] compose and run a
//! module, and [`Hooks`] cover its lifecycle. **Executor-agnostic** — it only
//! produces `impl Future + Send`, so it takes no async-runtime dependency; the
//! executor (tokio) lives at the service edge. See ADR 0005.

#![deny(missing_docs)]

mod context;
mod dispatch;
mod runtime;

pub use context::Context;
pub use dispatch::{DispatchAsync, Module};
pub use runtime::{Hooks, Runtime, RuntimeBuilder};
