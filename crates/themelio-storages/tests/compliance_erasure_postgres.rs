//! Compliance proof: backend-native erasure by subject on PostgreSQL
//! (ADR 0016, GDPR Art. 17). `erase_subject` is the durable-backend optimization
//! of the product's `purge` fan-out — one indexed delete by `subject_id`.
//!
//! **Env-gated:** skips when `DATABASE_URL` is unset (CI provides Postgres).

#![cfg(feature = "postgres")]

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sqlx::postgres::PgPool;
use themelio_foundation::compliance::DataSubjectId;
use themelio_foundation::time::{
    Clock, MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};
use themelio_storages::Backend;
use themelio_storages::postgres::PostgresBackend;

const SECOND_NANOS: i128 = 1_000_000_000;
static TABLE_SEQ: AtomicU64 = AtomicU64::new(0);

struct FixedClock;
impl Clock for FixedClock {
    fn now(&self) -> TrustedInstant {
        TrustedInstant::new(
            WallClock::from_nanos(SECOND_NANOS.saturating_mul(1_000)),
            MonotonicNanos::from_nanos(0),
            Traceability::Synced {
                source: SyncSource::Ntp,
                max_divergence: Duration::from_micros(50),
            },
        )
    }
}

fn unique_table() -> String {
    format!(
        "themelio_subj_test_{}_{}",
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
async fn erase_subject_removes_only_that_subject_and_is_idempotent() {
    let Some(url) = std::env::var("DATABASE_URL").ok() else {
        return; // no DATABASE_URL — skip
    };
    let pool = PgPool::connect(&url).await.expect("connect");
    let table = unique_table();
    let backend = PostgresBackend::with_table(pool.clone(), FixedClock, table.clone());
    backend.ensure_schema().await.expect("schema");

    let alice = DataSubjectId::new("subject:alice");
    let bob = DataSubjectId::new("subject:bob");
    backend
        .create_for_subject(b"a1", b"x".to_vec(), &alice)
        .await
        .unwrap();
    backend
        .create_for_subject(b"a2", b"y".to_vec(), &alice)
        .await
        .unwrap();
    backend
        .create_for_subject(b"b1", b"z".to_vec(), &bob)
        .await
        .unwrap();

    // Art. 17: erase all of alice's data in one indexed delete.
    let erased = backend.erase_subject(&alice).await.unwrap();
    assert_eq!(erased, 2);
    assert_eq!(backend.read(b"a1").await.unwrap(), None);
    assert_eq!(backend.read(b"a2").await.unwrap(), None);
    // bob is untouched.
    assert_eq!(backend.read(b"b1").await.unwrap(), Some(b"z".to_vec()));
    // Idempotent: a second erase removes nothing.
    assert_eq!(backend.erase_subject(&alice).await.unwrap(), 0);

    drop_table(&pool, &table).await;
}
