#![cfg(feature = "audit")]

//! Compliance proof: ECSPR records of services & transactions (Art. 26)
//! `[assumed]`.
//!
//! Referenced by `docs/compliance.md`: records must be durable and attributable
//! (WORM). The append-only, hash-chained audit + `OriginSnapshot` attribution
//! is the WORM guarantee — the chain makes the ledger tamper-evident and each
//! record names the investor it is for. (Durability across restarts is proven
//! separately in `compliance_file_logger.rs`.) RR-3 tracks the assumed mapping.

use std::time::Duration;

use themelio_foundation::audit::{AuditEntry, AuditRecord, ChainError, verify_chain};
use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_foundation::time::{
    MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};
use themelio_runtime::audit::Blake3;

fn transaction(investor: &str, action: &str, monotonic: u64) -> AuditRecord {
    AuditRecord::new(
        TrustedInstant::new(
            WallClock::from_nanos(1_700_000_000_000_000_000),
            MonotonicNanos::from_nanos(monotonic),
            Traceability::Synced {
                source: SyncSource::Ntp,
                max_divergence: Duration::from_micros(50),
            },
        ),
        OriginSnapshot::Principal(PrincipalId::new(investor)),
        CorrelationId::from_bytes([6u8; 16]),
        action,
    )
}

// Art. 26: the transaction ledger verifies, and each record is attributed to
// the investor it concerns.
#[test]
fn transaction_records_are_attributed_and_verify() {
    let r1 = AuditEntry::<Blake3>::genesis(transaction("investor:alice", "subscribe", 10));
    let r2 = AuditEntry::link(&r1, transaction("investor:bob", "subscribe", 20)).expect("link r2");
    let r3 = AuditEntry::link(&r2, transaction("investor:alice", "withdraw", 30)).expect("link r3");
    let ledger = [r1, r2, r3];

    assert_eq!(verify_chain(&ledger), Ok(()));
    assert_eq!(
        ledger[0].record.origin.principal().map(PrincipalId::as_str),
        Some("investor:alice")
    );
    assert_eq!(
        ledger[1].record.origin.principal().map(PrincipalId::as_str),
        Some("investor:bob")
    );
}

// Tampering a recorded transaction breaks the WORM chain and is detected.
#[test]
fn tampering_a_record_breaks_the_chain() {
    let r1 = AuditEntry::<Blake3>::genesis(transaction("investor:alice", "subscribe", 10));
    let r2 = AuditEntry::link(&r1, transaction("investor:bob", "subscribe", 20)).expect("link r2");
    let mut ledger = [r1, r2];
    ledger[0].record.action = "withdraw-all-FORGED".into();
    assert!(matches!(
        verify_chain(&ledger),
        Err(ChainError::BrokenLink { .. })
    ));
}
