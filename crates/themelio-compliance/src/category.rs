//! GDPR personal-data category markers (ADR 0008).
//!
//! Zero-sized markers implementing the spine's [`PiiCategory`]. They live here, in
//! the regulation-flavoured taxonomy crate, so `themelio-foundation` stays free
//! of framework-named types — a value is typed `Pii<String, Sensitive>`.

use themelio_foundation::pii::PiiCategory;

/// Ordinary personal data (GDPR Art. 4(1)).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Personal;

impl PiiCategory for Personal {
    const CATEGORY: &'static str = "personal";
}

/// Pseudonymised personal data (GDPR Art. 4(5)).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Pseudonymous;

impl PiiCategory for Pseudonymous {
    const CATEGORY: &'static str = "pseudonymous";
}

/// Special-category ("sensitive") personal data (GDPR Art. 9).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Sensitive;

impl PiiCategory for Sensitive {
    const CATEGORY: &'static str = "sensitive";
}
