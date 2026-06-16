//! Themelio regulatory taxonomy (spine tier).
//!
//! Mechanism-neutral classification and incident types that the eight v1
//! frameworks *profile over* (see `docs/compliance.md`). This is the one spine
//! crate permitted to carry regulation-flavoured names (e.g. `Nis2Class`),
//! because naming a regulatory *taxonomy* is its entire purpose — but the
//! types remain data, not policy. `#![no_std]`, synchronous, no `unsafe`.

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

extern crate alloc;

pub mod category;
pub mod classification;
pub mod reporting;
pub mod retention;
pub mod subject;

pub use category::{Personal, Pseudonymous, Sensitive};
pub use classification::{IncidentClass, Nis2Class, Severity};
pub use reporting::ReportingDeadline;
pub use retention::RetentionPolicy;
pub use subject::{DataSubjectId, Erasable};
