//! Themelio API adapters: protocol surfaces that expose a Themelio
//! [`Runtime`](themelio_runtime::Runtime) to the outside world without leaking
//! adapter idioms (`axum`/`hyper`/`tower` types) into any other crate's API.
//!
//! Each adapter lives behind its own feature so a consumer pays only for the
//! protocols it serves. Today there is one: the HTTP/JSON adapter built on
//! `axum` (the `axum` feature). More adapters can be added as sibling modules
//! behind their own features.

#![deny(missing_docs)]

/// HTTP/JSON adapter built on `axum` (the `axum` feature). Formerly themelio-api-axum.
#[cfg(feature = "axum")]
mod axum_adapter;
#[cfg(feature = "axum")]
pub use axum_adapter::*;
