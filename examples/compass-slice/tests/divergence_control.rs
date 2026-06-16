//! The M2 demo-as-test: the MiFID RTS 25 divergence predicate, asserted by a
//! Compass control over a real audit chain. Deterministic (no real clock).

use std::time::Duration;

use compass_slice::{Control, Event, chain_records, ingest};
use themelio::foundation::audit::{AuditRecord, verify_chain};
use themelio::foundation::correlation::CorrelationId;
use themelio::foundation::origin::{OriginSnapshot, PrincipalId};
use themelio::foundation::time::{
    MockClock, MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};

fn instant(divergence_micros: Option<u64>, monotonic: u64) -> TrustedInstant {
    let traceability = match divergence_micros {
        Some(micros) => Traceability::Synced {
            source: SyncSource::Ntp,
            max_divergence: Duration::from_micros(micros),
        },
        None => Traceability::Unverified,
    };
    TrustedInstant::new(
        WallClock::from_nanos(1_700_000_000_000_000_000),
        MonotonicNanos::from_nanos(monotonic),
        traceability,
    )
}

fn record(action: &str, divergence_micros: Option<u64>, monotonic: u64) -> AuditRecord {
    AuditRecord::new(
        instant(divergence_micros, monotonic),
        OriginSnapshot::Principal(PrincipalId::new("user:alice")),
        CorrelationId::NIL,
        action,
    )
}

fn rts25_hft() -> Control {
    Control {
        id: "MiFID-RTS25-CLOCK-HFT",
        description: "RTS 25 timestamp divergence ≤ 100 µs",
        max_divergence: Duration::from_micros(100),
    }
}

// The happy path: evidence ingested through a disciplined clock satisfies the
// control, and the chain verifies.
#[test]
fn disciplined_chain_satisfies_the_control() {
    let clock = MockClock::new(instant(Some(50), 10));
    let events = vec![
        Event::new("user:alice", "report-A"),
        Event::new("svc:engine", "report-B"),
    ];
    let chain = ingest(&clock, events).expect("ingest");

    assert_eq!(verify_chain(&chain), Ok(()));
    let report = rts25_hft().evaluate(&chain);
    assert!(report.satisfied);
    assert!(report.violations.is_empty());
    assert_eq!(report.entries_evaluated, 2);
}

// The headline distinction: an entry whose clock is Unverified violates the
// control, yet the chain's integrity is untouched — trust and integrity are
// orthogonal, exactly as RTS 25 evidence must show.
#[test]
fn undisciplined_entry_violates_control_but_chain_still_verifies() {
    let chain = chain_records(vec![
        record("report-A", Some(50), 10),
        record("report-B", None, 20), // Unverified
        record("report-C", Some(50), 30),
    ])
    .expect("chain");

    assert_eq!(
        verify_chain(&chain),
        Ok(()),
        "chain integrity is independent of clock trust"
    );
    let report = rts25_hft().evaluate(&chain);
    assert!(!report.satisfied);
    assert_eq!(report.violations, vec![1_u64]);
}

// The product picks the tier (RR-1): an entry over the HFT ceiling fails it but
// passes a looser tier — the same spine primitive expresses both.
#[test]
fn the_product_chooses_the_tier() {
    let chain = chain_records(vec![
        record("report-A", Some(50), 10),
        record("report-B", Some(500), 20), // 500 µs
    ])
    .expect("chain");

    assert!(!rts25_hft().evaluate(&chain).satisfied);

    let rfq_tier = Control {
        id: "MiFID-RTS25-CLOCK-RFQ",
        description: "RTS 25 timestamp divergence ≤ 1 ms",
        max_divergence: Duration::from_millis(1),
    };
    let report = rfq_tier.evaluate(&chain);
    assert!(report.satisfied);
    assert!(report.violations.is_empty());
}
