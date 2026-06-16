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

/// Runtime-tier audit sinks (the `audit` feature): the BLAKE3 `Hasher` and a
/// file-backed, chain-verifying `AuditLogger`. Formerly the `themelio-audit`
/// crate (ADR 0025).
#[cfg(feature = "audit")]
pub mod audit;

/// Hosted `SystemClock` (the `clock` feature): reads OS time and derives its
/// trusted-time divergence bound from the kernel NTP discipline. Formerly the
/// `themelio-clock` crate (ADR 0025).
#[cfg(feature = "clock")]
pub mod clock;

/// Argon2id password hashing (the `password` feature) over the spine `Secret`.
/// Formerly the `themelio-password` crate (ADR 0025).
#[cfg(feature = "password")]
pub mod password;

/// Multi-factor possession factor (the `mfa` feature): the `MfaMechanism` trait
/// and an email-code mechanism. Formerly the `themelio-mfa` crate (ADR 0025).
#[cfg(feature = "mfa")]
pub mod mfa;

/// PSD2 SCA login flow (the `auth` feature): composes the password and MFA
/// factors. Formerly the `themelio-auth` crate (ADR 0025).
#[cfg(feature = "auth")]
pub mod auth;

/// W3C Trace Context (the `tracing` feature): a total `traceparent`
/// parser/formatter. Formerly the `themelio-tracing` crate (ADR 0025).
#[cfg(feature = "tracing")]
pub mod tracing;
