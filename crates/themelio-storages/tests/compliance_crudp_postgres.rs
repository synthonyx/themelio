//! Compliance proof: persistent CRUDP + soft-delete/erasure on PostgreSQL
//! (ADR 0015). Referenced by `docs/compliance.md` GDPR Art. 5(1)(e) (soft-delete
//! preserves the deletion record) + Art. 17 (purge erases).
//!
//! **Env-gated:** these connect to a real database via `DATABASE_URL` and
//! skip (return early) when it is unset, so `cargo test`/preflight is green
//! without a database. CI provides a Postgres service and runs them for real.

#![cfg(feature = "postgres")]

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sqlx::postgres::PgPool;
use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_foundation::time::{
    Clock, MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};
use themelio_storages::postgres::{PostgresBackend, PostgresError};
use themelio_storages::{Backend, ErasableBackend};

const SECOND_NANOS: i128 = 1_000_000_000;
static TABLE_SEQ: AtomicU64 = AtomicU64::new(0);

/// A fixed-time clock (CRUDP does not depend on the reading).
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
        "themelio_kv_test_{}_{}",
        std::process::id(),
        TABLE_SEQ.fetch_add(1, Ordering::Relaxed)
    )
}

/// Connect + create an isolated table, or `None` when `DATABASE_URL` is unset.
async fn setup() -> Option<(PostgresBackend<FixedClock>, PgPool, String)> {
    let url = std::env::var("DATABASE_URL").ok()?;
    let pool = PgPool::connect(&url)
        .await
        .expect("connect to DATABASE_URL");
    let table = unique_table();
    let backend = PostgresBackend::with_table(pool.clone(), FixedClock, table.clone());
    backend.ensure_schema().await.expect("ensure schema");
    Some((backend, pool, table))
}

async fn drop_table(pool: &PgPool, table: &str) {
    let _ = sqlx::query(&format!("DROP TABLE IF EXISTS {table}"))
        .execute(pool)
        .await;
}

#[tokio::test]
async fn crudp_round_trip() {
    let Some((backend, pool, table)) = setup().await else {
        return; // no DATABASE_URL — skip
    };

    backend.create(b"alice", b"data".to_vec()).await.unwrap();
    assert_eq!(
        backend.read(b"alice").await.unwrap(),
        Some(b"data".to_vec())
    );
    // create on an existing key is rejected.
    assert!(matches!(
        backend.create(b"alice", b"other".to_vec()).await,
        Err(PostgresError::AlreadyExists)
    ));
    // update replaces; update on an absent key is NotFound.
    backend.update(b"alice", b"data2".to_vec()).await.unwrap();
    assert_eq!(
        backend.read(b"alice").await.unwrap(),
        Some(b"data2".to_vec())
    );
    assert!(matches!(
        backend.update(b"ghost", b"x".to_vec()).await,
        Err(PostgresError::NotFound)
    ));
    // delete is a hard remove (idempotent).
    backend.delete(b"alice").await.unwrap();
    assert_eq!(backend.read(b"alice").await.unwrap(), None);
    backend.delete(b"alice").await.unwrap();

    drop_table(&pool, &table).await;
}

#[tokio::test]
async fn soft_delete_tombstones_and_purge_erases() {
    let Some((backend, pool, table)) = setup().await else {
        return;
    };

    backend.create(b"bob", b"pii".to_vec()).await.unwrap();
    let origin = OriginSnapshot::Principal(PrincipalId::new("user:dpo"));
    backend.soft_delete(b"bob", origin.clone()).await.unwrap();

    // Art. 5(1)(e): the value is gone from the active view, the deletion recorded.
    assert_eq!(backend.read(b"bob").await.unwrap(), None);
    assert!(backend.paginate(None, 10).await.unwrap().entries.is_empty());
    assert_eq!(
        backend.tombstone(b"bob").await.unwrap(),
        Some(themelio_storages::Tombstone::new(origin))
    );

    // Art. 17: purge erases the key and its tombstone — no trace.
    let keys: [&[u8]; 1] = [b"bob"];
    backend.purge(&keys).await.unwrap();
    assert_eq!(backend.tombstone(b"bob").await.unwrap(), None);

    drop_table(&pool, &table).await;
}
