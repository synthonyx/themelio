//! Themelio runtime-tier audit sinks.
//!
//! Concrete implementations of the spine's audit ports
//! (`themelio_foundation::audit`): [`Blake3`], the hosted-default
//! [`Hasher`](themelio_foundation::audit::Hasher), and [`FileAuditLogger`], a
//! file-backed [`AuditLogger`](themelio_foundation::audit::AuditLogger) that
//! reconstructs and verifies its hash chain when reopened. The chain *logic*
//! lives in the spine; this crate supplies the primitive and the durable sink
//! (ADR 0003 — hasher-parametric chain; ADR 0004 — entry shape / encoding).

#![deny(missing_docs)]

mod file;
mod hasher;

pub use file::{FileAuditError, FileAuditLogger};
pub use hasher::Blake3;
