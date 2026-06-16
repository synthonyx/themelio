#![cfg(feature = "audit")]

//! Compliance proof: MiFID II record-keeping (Art. 16(6)) `[assumed]`.
//!
//! Referenced by `docs/compliance.md`: records of services & transactions must
//! be durable, retrievable, integrity-protected, and attributable. The existing
//! append-only, hash-chained `FileAuditLogger` (fsync-durable, reopen-verified)
//! together with `OriginSnapshot` attribution is the WORM guarantee — no
//! `Sealed` type is needed (the chain *is* the seal), the same reuse ECSPR
//! Art. 26 demonstrates. RR-1 tracks the assumed article mapping and the
//! divergence tier (product policy).

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use themelio_foundation::audit::{AuditLogger, AuditRecord};
use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_foundation::time::{
    MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};
use themelio_runtime::audit::{FileAuditError, FileAuditLogger};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_path(tag: &str) -> std::path::PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "themelio-mifid-{tag}-{}-{n}.log",
        std::process::id()
    ));
    path
}

fn transaction(party: &str, action: &str, monotonic: u64) -> AuditRecord {
    AuditRecord::new(
        TrustedInstant::new(
            WallClock::from_nanos(1_700_000_000_000_000_000),
            MonotonicNanos::from_nanos(monotonic),
            Traceability::Synced {
                source: SyncSource::Ntp,
                max_divergence: Duration::from_micros(50),
            },
        ),
        OriginSnapshot::Principal(PrincipalId::new(party)),
        CorrelationId::from_bytes([9u8; 16]),
        action,
    )
}

// Art. 16(6): records are durable + retrievable (survive a restart),
// integrity-protected (reopen re-verifies the chain), and attributable (each
// names its party and carries its trusted-time divergence bound).
#[test]
fn records_are_durable_retrievable_and_attributable() {
    let path = temp_path("records");
    {
        let mut logger = FileAuditLogger::open(&path).expect("open");
        logger
            .append(transaction("client:alice", "order-placed", 10))
            .expect("a");
        logger
            .append(transaction("client:bob", "order-filled", 20))
            .expect("b");
        logger
            .append(transaction("client:alice", "order-settled", 30))
            .expect("c");
    } // dropped: flushed + synced to the device (durable)

    // Retrievable + integrity-protected: reopen reconstructs and re-verifies.
    let reopened = FileAuditLogger::open(&path).expect("reopen verifies the chain");
    let tail = reopened.last().expect("chain not empty").clone();
    assert_eq!(tail.sequence, 2);
    // Attributable + trusted-time-stamped.
    assert_eq!(
        tail.record.origin.principal().map(PrincipalId::as_str),
        Some("client:alice")
    );
    assert!(matches!(
        tail.record.time.traceability,
        Traceability::Synced { .. }
    ));

    std::fs::remove_file(&path).ok();
}

// Art. 16(6) integrity: an on-disk tamper is detected when the chain is
// reopened — the records cannot be silently rewritten.
#[test]
fn tampered_records_fail_to_reopen() {
    let path = temp_path("tamper");
    {
        let mut logger = FileAuditLogger::open(&path).expect("open");
        logger
            .append(transaction("client:alice", "order-placed", 10))
            .expect("a");
        logger
            .append(transaction("client:bob", "order-filled", 20))
            .expect("b");
    }

    let mut bytes = std::fs::read(&path).expect("read");
    let mid = bytes.len().checked_div(2).expect("non-empty file");
    bytes[mid] ^= 0xff;
    std::fs::write(&path, &bytes).expect("write tampered");

    match FileAuditLogger::open(&path) {
        Err(FileAuditError::Chain(_) | FileAuditError::Corrupt(_)) => {}
        other => panic!("tampered records must not verify: {other:?}"),
    }

    std::fs::remove_file(&path).ok();
}
