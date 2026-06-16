#![cfg(feature = "audit")]

//! Compliance proof: DORA Art. 19 major-incident reporting (ADR 0017).
//!
//! Referenced by `docs/compliance.md`: a major incident (`Severity::Critical`,
//! the product-chosen reporting threshold) must be notified within 24 hours of
//! awareness. The kit provides the deadline clock (`ReportingDeadline`) and the
//! attributable audit evidence (the hash-chained log); the threshold and the
//! notification channel are product policy. Reuses the spine `Severity` +
//! `ReportingDeadline` + `TrustedInstant` and the runtime audit chain — no
//! framework-named primitive (no `themelio-incident` crate).

use std::time::Duration;

use themelio_foundation::audit::{AuditEntry, AuditRecord, verify_chain};
use themelio_foundation::compliance::{ReportingDeadline, Severity};
use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_foundation::time::{
    MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};
use themelio_runtime::audit::Blake3;

const SECOND_NANOS: i128 = 1_000_000_000;
const HOUR_SECS: i128 = 3_600;

fn at_hours(hours: i128) -> TrustedInstant {
    let nanos = hours.saturating_mul(HOUR_SECS).saturating_mul(SECOND_NANOS);
    TrustedInstant::new(
        WallClock::from_nanos(nanos),
        MonotonicNanos::from_nanos(0),
        Traceability::Synced {
            source: SyncSource::Ntp,
            max_divergence: Duration::from_micros(50),
        },
    )
}

// Art. 19: the 24-hour reporting clock starts when a Critical incident is
// detected; the report is on time before the window and overdue after it.
#[test]
fn major_incident_reporting_deadline() {
    // Severity::Critical is the reporting threshold (product picks the cut; the
    // spine carries the ordered taxonomy).
    assert!(Severity::Critical >= Severity::High);

    let detected = at_hours(0);
    let deadline = ReportingDeadline::new(Duration::from_secs(24 * 60 * 60));

    assert!(!deadline.is_overdue(at_hours(12), detected)); // within 24h
    assert!(deadline.is_overdue(at_hours(30), detected)); // past 24h
}

// Art. 19: the incident is recorded as durable, attributable audit evidence —
// the hash-chained log carries who reported it and when, and verifies.
#[test]
fn major_incident_is_recorded_as_attributable_evidence() {
    let detected = AuditRecord::new(
        at_hours(0),
        OriginSnapshot::Principal(PrincipalId::new("ciso:alice")),
        CorrelationId::from_bytes([7u8; 16]),
        "dora-major-incident-detected:critical",
    );
    let reported = AuditRecord::new(
        at_hours(6),
        OriginSnapshot::Principal(PrincipalId::new("ciso:alice")),
        CorrelationId::from_bytes([7u8; 16]),
        "dora-major-incident-reported",
    );

    let genesis = AuditEntry::<Blake3>::genesis(detected);
    let follow = AuditEntry::link(&genesis, reported).expect("link");
    let chain = [genesis, follow];

    assert_eq!(verify_chain(&chain), Ok(()));
    assert_eq!(
        chain[0].record.origin.principal().map(PrincipalId::as_str),
        Some("ciso:alice")
    );
}
