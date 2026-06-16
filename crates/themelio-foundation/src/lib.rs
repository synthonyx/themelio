//! Themelio spine — the shared compliance vocabulary.
//!
//! This crate is `#![no_std]` + `alloc`, **synchronous**, dependency-free, and
//! `forbid(unsafe_code)`. It is consumed by the whole hosted runtime tier and
//! by external consumers including the Synthonyx EOS kernel. Nothing here may
//! import `std`, `tokio`, `http`, or any async runtime. See
//! `docs/architecture.md` and `CLAUDE.md`.
//!
//! Modules land here as primitives are implemented (see the
//! `adding-a-compliance-primitive` skill):
//! `origin`, `time` (`Clock`/`TrustedInstant`), `correlation`, `secret`,
//! `pii`, `audit` (entry + `Hasher`-parametric chain), `config`, `error`, `get`.

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

extern crate alloc;

pub mod audit;
pub mod config;
pub mod correlation;
pub mod error;
pub mod event;
pub mod origin;
pub mod pii;
pub mod secret;
pub mod time;

/// EU regulatory taxonomy (the `compliance` feature) — classification, incident,
/// retention and subject types the frameworks profile over. Formerly the
/// `themelio-compliance` crate (ADR 0025).
#[cfg(feature = "compliance")]
pub mod compliance;

/// Safe-math numeric primitives (the `primitives` feature) — `Decimal`, `Money`,
/// `Currency`. Formerly the `themelio-primitives` crate (ADR 0025).
#[cfg(feature = "primitives")]
pub mod primitives;
