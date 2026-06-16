#![cfg(feature = "audit")]

//! Compliance proof: file-backed audit logger (ADR 0003, ADR 0004).
//!
//! Referenced by `docs/compliance.md`:
//!   - DORA Art. 9  — audit-trail retention: round-trip and reopen.
//!   - DORA Art. 9  — durability across restarts (reopen re-verifies the chain).
//!   - DORA Art. 32 — audit-log integrity: hash-chained entries (BLAKE3).
//!   - DORA Art. 32 — audit-log integrity: concurrent writers (Mutex-guarded).
//!   - ISO/IEC 27001 A.8.15 — logging: integrity of the audit trail.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use themelio_foundation::audit::{AuditLogger, AuditRecord};
use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_foundation::time::{
    MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};

use themelio_runtime::audit::{FileAuditError, FileAuditLogger};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// A unique temp path per call — process id plus a run-local counter, so no
/// reliance on a wall clock (which a `disallowed-methods` lint may forbid).
fn temp_path(tag: &str) -> std::path::PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "themelio-audit-{tag}-{}-{n}.log",
        std::process::id()
    ));
    path
}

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
        OriginSnapshot::Principal(PrincipalId::new("user:alice")),
        CorrelationId::from_bytes([3u8; 16]),
        action,
    )
}

// DORA Art. 9: entries written through the logger round-trip — appending links
// each entry to the previous one, and the returned entries form a chain.
#[test]
fn append_links_entries() {
    let path = temp_path("append");
    let mut logger = FileAuditLogger::open(&path).expect("open");

    let a = logger.append(record("create", 10)).expect("append a");
    let b = logger.append(record("update", 20)).expect("append b");
    assert_eq!(a.sequence, 0);
    assert_eq!(b.sequence, 1);
    assert_eq!(b.prev_hash, a.entry_hash());

    std::fs::remove_file(&path).ok();
}

// DORA Art. 9: durability across restarts. After dropping the logger, reopening
// the same file reconstructs and re-verifies the chain, and new appends
// continue it without a break.
#[test]
fn reopen_reconstructs_and_continues_chain() {
    let path = temp_path("reopen");
    {
        let mut logger = FileAuditLogger::open(&path).expect("open");
        logger.append(record("create", 10)).expect("a");
        logger.append(record("update", 20)).expect("b");
    } // logger dropped — bytes are flushed and synced

    let mut reopened = FileAuditLogger::open(&path).expect("reopen verifies chain");
    let tail = reopened.last().expect("chain not empty").clone();
    assert_eq!(tail.sequence, 1);

    // A new append continues from the reconstructed tail.
    let c = reopened
        .append(record("delete", 30))
        .expect("append after reopen");
    assert_eq!(c.sequence, 2);
    assert_eq!(c.prev_hash, tail.entry_hash());

    std::fs::remove_file(&path).ok();
}

// DORA Art. 32 / ISO A.8.15: tampering with the file on disk is detected when
// the chain is reopened — verification rejects a broken link (or a corrupt
// frame, if the flipped byte lands in a length prefix).
#[test]
fn on_disk_tamper_is_detected_on_reopen() {
    let path = temp_path("tamper");
    {
        let mut logger = FileAuditLogger::open(&path).expect("open");
        logger.append(record("create", 10)).expect("a");
        logger.append(record("escalate", 20)).expect("b");
    }

    // Flip a byte near the middle of the file (within a recorded entry).
    let mut bytes = std::fs::read(&path).expect("read");
    let mid = bytes.len().checked_div(2).expect("non-empty file");
    bytes[mid] ^= 0xff;
    std::fs::write(&path, &bytes).expect("write tampered");

    match FileAuditLogger::open(&path) {
        Err(FileAuditError::Chain(_) | FileAuditError::Corrupt(_)) => {}
        Ok(_) => panic!("tampered chain should not verify"),
        Err(other) => panic!("unexpected error: {other}"),
    }

    std::fs::remove_file(&path).ok();
}

// DORA Art. 32: concurrent writers. Many threads append through one
// Mutex-guarded logger; the chain stays intact and every append lands. A real
// shared monotonic clock is non-decreasing, so the records carry a constant
// monotonic reading (equal is allowed; the chain links by hash regardless).
#[test]
fn concurrent_writers_keep_chain_intact() {
    const THREADS: u64 = 8;
    const PER_THREAD: u64 = 25;

    let path = temp_path("concurrent");
    let logger = Arc::new(Mutex::new(FileAuditLogger::open(&path).expect("open")));

    let handles: Vec<_> = (0..THREADS)
        .map(|_| {
            let logger = Arc::clone(&logger);
            thread::spawn(move || {
                for _ in 0..PER_THREAD {
                    let mut guard = logger.lock().expect("lock");
                    guard.append(record("touch", 1)).expect("concurrent append");
                }
            })
        })
        .collect();
    for handle in handles {
        handle.join().expect("thread join");
    }
    drop(logger);

    // Reopen: the persisted chain verifies end to end and holds every entry.
    let reopened = FileAuditLogger::open(&path).expect("reopen verifies chain");
    let tail = reopened.last().expect("chain not empty");
    let expected_total = THREADS.wrapping_mul(PER_THREAD);
    assert_eq!(tail.sequence, expected_total.wrapping_sub(1));

    std::fs::remove_file(&path).ok();
}
