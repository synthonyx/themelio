//! Compliance proof: AEAD encryption-at-rest on PostgreSQL (ADR 0016, GDPR
//! Art. 32). When the backend is keyed, every value is XChaCha20Poly1305-encrypted
//! at rest; the round-trip is transparent and a wrong key cannot decrypt.
//!
//! **Env-gated:** skips when `DATABASE_URL` is unset (CI provides Postgres).

#![cfg(feature = "postgres")]

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sqlx::Row;
use sqlx::postgres::PgPool;
use themelio_foundation::secret::Secret;
use themelio_foundation::time::{
    Clock, MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};
use themelio_storages::Backend;
use themelio_storages::postgres::{PostgresBackend, PostgresError};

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
        "themelio_enc_test_{}_{}",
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
async fn values_are_encrypted_at_rest_and_round_trip_transparently() {
    let Some(url) = std::env::var("DATABASE_URL").ok() else {
        return; // no DATABASE_URL — skip
    };
    let pool = PgPool::connect(&url).await.expect("connect");
    let table = unique_table();
    let backend = PostgresBackend::with_table(pool.clone(), FixedClock, table.clone())
        .with_encryption(Secret::new([7u8; 32]));
    backend.ensure_schema().await.expect("schema");

    let plaintext = b"sensitive-personal-data-12345".to_vec();
    backend.create(b"ssn", plaintext.clone()).await.unwrap();

    // Transparent: read returns the plaintext.
    assert_eq!(backend.read(b"ssn").await.unwrap(), Some(plaintext.clone()));

    // At rest: the raw stored column is NOT the plaintext — it is ciphertext,
    // longer by the nonce (24) + tag (16) overhead.
    let stored: Vec<u8> = sqlx::query(&format!("SELECT value FROM {table} WHERE key = $1"))
        .bind(b"ssn".to_vec())
        .fetch_one(&pool)
        .await
        .unwrap()
        .try_get::<Vec<u8>, _>("value")
        .unwrap();
    assert_ne!(stored, plaintext);
    assert!(stored.len() > plaintext.len());

    drop_table(&pool, &table).await;
}

#[tokio::test]
async fn a_wrong_key_cannot_decrypt() {
    let Some(url) = std::env::var("DATABASE_URL").ok() else {
        return;
    };
    let pool = PgPool::connect(&url).await.expect("connect");
    let table = unique_table();

    let writer = PostgresBackend::with_table(pool.clone(), FixedClock, table.clone())
        .with_encryption(Secret::new([1u8; 32]));
    writer.ensure_schema().await.expect("schema");
    writer.create(b"k", b"secret".to_vec()).await.unwrap();

    // A backend over the same table with a different key cannot decrypt.
    let reader = PostgresBackend::with_table(pool.clone(), FixedClock, table.clone())
        .with_encryption(Secret::new([2u8; 32]));
    assert!(matches!(
        reader.read(b"k").await,
        Err(PostgresError::Crypto)
    ));

    drop_table(&pool, &table).await;
}
