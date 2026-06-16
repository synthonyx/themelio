//! `compass-slice` — a thin GRC vertical built against the Themelio spine.
//!
//! This is the **M2 falsification test**. A Compass-style governance / risk /
//! compliance slice ingests business events into a real audit chain, maps them
//! to a product control, and asserts the MiFID II RTS 25 clock-divergence
//! predicate over the chain — using *only* spine primitives (trusted time + the
//! `Hasher`-parametric audit chain from M1).
//!
//! The deliverable is the finding: **the spine needed no product-shaped type.**
//! Every product concept here — [`Control`], [`ComplianceReport`], [`Event`] —
//! lives in this consumer crate, expressed as policy over mechanism-neutral
//! primitives. The spine supplies `Traceability` + `traceable_within` (the
//! bound and the predicate) and the audit chain (`AuditEntry`, `verify_chain`,
//! `Blake3`); Compass supplies the regulation → control mapping, the chosen
//! tier, and the customer-facing verdict. See `docs/consuming-themelio.md`
//! ("Compass — the GRC beachhead that proves the spine") and the guide.
//!
//! This slice is deliberately thin: it depends on the M1 surface only (no M3
//! runtime/storage/HTTP), and asserts the divergence predicate only (the
//! erasure predicate awaits the classification / `Erasable` primitives).

mod control;
mod evidence;

pub use control::{ComplianceReport, Control};
pub use evidence::{Event, chain_records, ingest};
