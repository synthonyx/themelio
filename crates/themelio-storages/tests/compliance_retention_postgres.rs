//! Compliance proof: persistent retention sweep on PostgreSQL (ADR 0015).
//! Referenced by `docs/compliance.md` GDPR Art. 5(1)(e) — storage limitation
//! against a durable backend.
//!
//! **Env-gated:** skips when `DATABASE_URL` is unset (CI provides Postgres).

#![cfg(feature = "postgres")]

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sqlx::postgres::PgPool;
use themelio_foundation::compliance::RetentionPolicy;
use themelio_foundation::time::{
    Clock, MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};
use themelio_storages::postgres::PostgresBackend;
use themelio_storages::{Backend, ErasableBackend, RetentionBackend};

const SECOND_NANOS: i128 = 1_000_000_000;
static TABLE_SEQ: AtomicU64 = AtomicU64::new(0);

fn at_secs(secs: i128) -> TrustedInstant {
    TrustedInstant::new(
        WallClock::from_nanos(secs.saturating_mul(SECOND_NANOS)),
        MonotonicNanos::from_nanos(0),
        Traceability::Synced {
            source: SyncSource::Ntp,
            max_divergence: Duration::from_micros(50),
        },
    )
}

/// A clock whose `now()` advances by `step_secs` each call, so successive writes
/// land at successively later instants (for retention by age).
struct AdvancingClock {
    next: AtomicU64,
    step_secs: u64,
}

impl Clock for AdvancingClock {
    fn now(&self) -> TrustedInstant {
        let n = self.next.fetch_add(1, Ordering::Relaxed);
        at_secs(i128::from(n).saturating_mul(i128::from(self.step_secs)))
    }
}

fn unique_table() -> String {
    format!(
        "themelio_ret_test_{}_{}",
        std::process::id(),
        TABLE_SEQ.fetch_add(1, Ordering::Relaxed)
    )
}

async fn drop_table(pool: &PgPool, table: &str) {
    let _ = sqlx::query(&format!("DROP TABLE IF EXISTS {table}"))
        .execute(pool)
        .await;
}

#[tokio::test]
async fn apply_retention_sweeps_expired_keeps_fresh() {
    let Some(url) = std::env::var("DATABASE_URL").ok() else {
        return; // no DATABASE_URL — skip
    };
    let pool = PgPool::connect(&url).await.expect("connect");
    let table = unique_table();
    // 1-hour steps: writes land at t = 0h, 1h, 2h.
    let backend = PostgresBackend::with_table(
        pool.clone(),
        AdvancingClock {
            next: AtomicU64::new(0),
            step_secs: 3600,
        },
        table.clone(),
    );
    backend.ensure_schema().await.expect("schema");

    backend.create(b"a", b"1".to_vec()).await.unwrap();
    backend.create(b"b", b"2".to_vec()).await.unwrap();
    backend.create(b"c", b"3".to_vec()).await.unwrap();

    // As of t = 3h, keep at most 1.5h: a (3h old) and b (2h old) expire; c (1h) stays.
    let swept = backend
        .apply_retention(
            at_secs(10_800),
            RetentionPolicy::new(Duration::from_secs(5_400)),
        )
        .await
        .unwrap();
    assert_eq!(swept, 2);

    assert_eq!(backend.read(b"a").await.unwrap(), None);
    assert_eq!(backend.read(b"b").await.unwrap(), None);
    assert_eq!(backend.read(b"c").await.unwrap(), Some(b"3".to_vec()));
    // The expired entry became a system-attributed tombstone.
    assert!(backend.tombstone(b"a").await.unwrap().is_some());

    drop_table(&pool, &table).await;
}
