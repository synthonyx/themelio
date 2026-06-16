//! Compliance proof: age-based retention (ADR 0010).
//!
//! Referenced by `docs/compliance.md`: GDPR Art. 5(1)(e) — storage limitation:
//! a retention sweep removes data older than the policy's max age.

#![cfg(feature = "memory")]

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use themelio_foundation::compliance::RetentionPolicy;
use themelio_foundation::time::{Clock, MonotonicNanos, Traceability, TrustedInstant, WallClock};
use themelio_storages::memory::MemoryBackend;
use themelio_storages::{Backend, ErasableBackend, RetentionBackend};

const SECOND_NANOS: i128 = 1_000_000_000;

fn instant_at_secs(secs: i128) -> TrustedInstant {
    TrustedInstant::new(
        WallClock::from_nanos(secs.saturating_mul(SECOND_NANOS)),
        MonotonicNanos::from_nanos(0),
        Traceability::Unverified,
    )
}

/// A clock whose `now()` advances by `step_secs` each call, so successive writes
/// land at successively later instants (0, step, 2·step, …).
struct AdvancingClock {
    next: AtomicU64,
    step_secs: u64,
}

impl AdvancingClock {
    fn new(step_secs: u64) -> Self {
        Self {
            next: AtomicU64::new(0),
            step_secs,
        }
    }
}

impl Clock for AdvancingClock {
    fn now(&self) -> TrustedInstant {
        let n = self.next.fetch_add(1, Ordering::Relaxed);
        let secs = i128::from(n).saturating_mul(i128::from(self.step_secs));
        instant_at_secs(secs)
    }
}

#[tokio::test]
async fn apply_retention_sweeps_expired_keeps_fresh() {
    // 1-hour steps: writes land at t = 0h, 1h, 2h.
    let backend = MemoryBackend::with_clock(AdvancingClock::new(3600));
    backend.create(b"a", b"1".to_vec()).await.unwrap();
    backend.create(b"b", b"2".to_vec()).await.unwrap();
    backend.create(b"c", b"3".to_vec()).await.unwrap();

    // As of t = 3h, keep at most 1.5h: `a` (3h old) and `b` (2h old) expire;
    // `c` (1h old) stays.
    let now = instant_at_secs(10_800); // 3h
    let policy = RetentionPolicy::new(Duration::from_secs(5_400)); // 1.5h
    let swept = backend.apply_retention(now, policy).await.unwrap();
    assert_eq!(swept, 2);

    assert_eq!(backend.read(b"a").await.unwrap(), None);
    assert_eq!(backend.read(b"b").await.unwrap(), None);
    assert_eq!(backend.read(b"c").await.unwrap(), Some(b"3".to_vec()));

    // Expired data is gone, but a tombstone records that retention removed it.
    assert!(backend.tombstone(b"a").await.unwrap().is_some());
    assert!(backend.tombstone(b"c").await.unwrap().is_none());
}

#[tokio::test]
async fn no_clock_backend_never_expires() {
    // MemoryBackend::new() uses NoClock (far-future writes) — retention is a
    // safe no-op, so a non-retention backend can't accidentally erase its data.
    let backend = MemoryBackend::new();
    backend.create(b"k", b"v".to_vec()).await.unwrap();

    let swept = backend
        .apply_retention(
            instant_at_secs(1_000_000),
            RetentionPolicy::new(Duration::from_secs(1)),
        )
        .await
        .unwrap();
    assert_eq!(swept, 0);
    assert_eq!(backend.read(b"k").await.unwrap(), Some(b"v".to_vec()));
}
