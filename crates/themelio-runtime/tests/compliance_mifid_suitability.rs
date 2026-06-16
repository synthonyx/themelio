#![cfg(feature = "audit")]

//! Compliance proof: MiFID II appropriateness/suitability (Art. 25) `[assumed]`.
//!
//! Referenced by `docs/compliance.md`: the assessment *outcome* is recorded and
//! attributable. The assessment *logic* (appropriate / not) is product policy
//! (Compass) — the kit records the attributable, trusted-time-stamped outcome in
//! the integrity-protected audit chain. RR-1 tracks the assumed article mapping.

use std::time::Duration;

use themelio_foundation::audit::{AuditEntry, AuditRecord, verify_chain};
use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_foundation::time::{
    MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};
use themelio_runtime::audit::Blake3;

#[test]
fn suitability_outcome_is_recorded_and_attributable() {
    // The product (Compass) ran the assessment; the kit records its outcome.
    let outcome = AuditRecord::new(
        TrustedInstant::new(
            WallClock::from_nanos(1_700_000_000_000_000_000),
            MonotonicNanos::from_nanos(10),
            Traceability::Synced {
                source: SyncSource::Ntp,
                max_divergence: Duration::from_micros(50),
            },
        ),
        OriginSnapshot::Principal(PrincipalId::new("client:alice")),
        CorrelationId::from_bytes([8u8; 16]),
        "mifid-suitability-assessed:appropriate",
    );

    // Attributable to the assessed client, and trusted-time-stamped.
    assert_eq!(
        outcome.origin.principal().map(PrincipalId::as_str),
        Some("client:alice")
    );
    assert!(matches!(
        outcome.time.traceability,
        Traceability::Synced { .. }
    ));

    // And it sits in the integrity-protected audit record.
    let entry = AuditEntry::<Blake3>::genesis(outcome);
    assert_eq!(verify_chain(&[entry]), Ok(()));
}
