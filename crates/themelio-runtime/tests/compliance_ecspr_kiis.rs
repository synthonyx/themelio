#![cfg(feature = "audit")]

//! Compliance proof: ECSPR Key Investment Information Sheet (Art. 23–24 +
//! Annex I) `[assumed]`.
//!
//! Referenced by `docs/compliance.md`: the KIIS must be kept updated and
//! integrity/version-tracked. The kit tracks the *version history* as a
//! hasher-chained audit (the KIIS content is product data, not a spine type);
//! the chain makes the version history tamper-evident. RR-3 tracks the assumed
//! mapping.

use std::time::Duration;

use themelio_foundation::audit::{AuditEntry, AuditRecord, ChainError, verify_chain};
use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_foundation::time::{
    MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};
use themelio_runtime::audit::Blake3;

fn record(action: &str, monotonic: u64) -> AuditRecord {
    AuditRecord::new(
        TrustedInstant::new(
            WallClock::from_nanos(1_700_000_000_000_000_000),
            MonotonicNanos::from_nanos(monotonic),
            Traceability::Synced {
                source: SyncSource::Ntp,
                max_divergence: Duration::from_micros(50),
            },
        ),
        OriginSnapshot::Principal(PrincipalId::new("issuer:acme")),
        CorrelationId::from_bytes([5u8; 16]),
        action,
    )
}

// Art. 23–24: the sequence of KIIS versions forms an integrity-tracked history.
#[test]
fn kiis_version_history_verifies() {
    let v1 = AuditEntry::<Blake3>::genesis(record("kiis-published-v1", 10));
    let v2 = AuditEntry::link(&v1, record("kiis-updated-v2", 20)).expect("link v2");
    let v3 = AuditEntry::link(&v2, record("kiis-updated-v3", 30)).expect("link v3");
    let history = [v1, v2, v3];
    assert_eq!(verify_chain(&history), Ok(()));
}

// Tampering a recorded KIIS version breaks the chain and is detected.
#[test]
fn tampering_a_kiis_version_is_detected() {
    let v1 = AuditEntry::<Blake3>::genesis(record("kiis-published-v1", 10));
    let v2 = AuditEntry::link(&v1, record("kiis-updated-v2", 20)).expect("link v2");
    let mut history = [v1, v2];
    history[0].record.action = "kiis-published-v1-FORGED".into();
    assert!(matches!(
        verify_chain(&history),
        Err(ChainError::BrokenLink { .. })
    ));
}
