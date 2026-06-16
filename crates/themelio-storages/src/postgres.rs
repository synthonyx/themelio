//! Themelio PostgreSQL [`Backend`] (ADR 0015, ADR 0016).
//!
//! A durable, `sqlx`-backed implementation of the storage traits behind the
//! executor-agnostic [`Backend`] trait: CRUDP, soft-delete tombstones
//! ([`ErasableBackend`]), and age-based retention ([`RetentionBackend`]). Rows
//! are clock-stamped on write (the caller injects a [`Clock`](themelio_foundation::time::Clock)) so retention can
//! sweep by age.
//!
//! Two production-hardening extensions (ADR 0016):
//! - **Subject erasure** (GDPR Art. 17): [`create_for_subject`] tags a row with a
//!   [`DataSubjectId`](themelio_foundation::compliance::DataSubjectId); [`erase_subject`] does one indexed hard delete.
//! - **Encryption-at-rest** (GDPR Art. 32): [`with_encryption`] enables AEAD
//!   (XChaCha20Poly1305) on the value column — every value is encrypted at rest
//!   when a key is present; keys stay plaintext so lookup/paginate/erase work.
//!
//! `sqlx`/`tokio`/the crypto deps are confined to this crate — they never appear
//! in any other crate's API. The minimal `sqlx` feature set carries no TLS (a
//! deployment concern of the consuming application).
//!
//! [`create_for_subject`]: crate::postgres::PostgresBackend::create_for_subject
//! [`erase_subject`]: crate::postgres::PostgresBackend::erase_subject
//! [`with_encryption`]: crate::postgres::PostgresBackend::with_encryption

use core::future::Future;

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use sqlx::Row;
use sqlx::postgres::PgPool;
use themelio_foundation::compliance::{DataSubjectId, RetentionPolicy};
use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_foundation::secret::Secret;
use themelio_foundation::time::{Clock, TrustedInstant};

use crate::{Backend, ErasableBackend, Page, RetentionBackend, Tombstone};

/// The text marker stored for a `System`-attributed tombstone (a `NULL`
/// `tombstone_origin` would be ambiguous with "no row").
const SYSTEM_ORIGIN: &str = "__system__";

/// XChaCha20Poly1305 nonce width (bytes) — large enough for random nonces.
const NONCE_LEN: usize = 24;

/// A PostgreSQL key-value [`Backend`], generic over the [`Clock`] that stamps
/// write-times for retention. The caller provides a connection pool and a clock,
/// and optionally an encryption key via [`with_encryption`](Self::with_encryption).
pub struct PostgresBackend<C> {
    pool: PgPool,
    clock: C,
    table: String,
    cipher: Option<XChaCha20Poly1305>,
}

impl<C: Clock + Send + Sync> PostgresBackend<C> {
    /// A backend over `pool`, stamping writes from `clock`, using the default
    /// table `themelio_kv`.
    #[must_use]
    pub fn new(pool: PgPool, clock: C) -> Self {
        Self::with_table(pool, clock, "themelio_kv")
    }

    /// A backend using a caller-chosen `table` name (e.g. for test isolation).
    ///
    /// The name is the one SQL token interpolated rather than bound, so it must
    /// be a trusted identifier matching `[A-Za-z0-9_]+`. It is developer-supplied
    /// (never external input); a `debug_assert` guards the contract in
    /// dev/test builds.
    #[must_use]
    pub fn with_table(pool: PgPool, clock: C, table: impl Into<String>) -> Self {
        let table = table.into();
        debug_assert!(
            !table.is_empty()
                && table
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_'),
            "table name must be a `[A-Za-z0-9_]+` identifier (it is interpolated, not bound)"
        );
        Self {
            pool,
            clock,
            table,
            cipher: None,
        }
    }

    /// Enable AEAD (XChaCha20Poly1305) encryption-at-rest of the value column,
    /// keyed by `key` (ADR 0016). Every value written while encryption is enabled
    /// is encrypted; keys stay plaintext, so lookup/paginate/erasure still work.
    ///
    /// Takes `key` by value deliberately: the `Secret` is consumed here and
    /// zeroized on drop, rather than left lingering in the caller's scope.
    #[must_use]
    #[allow(clippy::needless_pass_by_value)]
    pub fn with_encryption(mut self, key: Secret<[u8; 32]>) -> Self {
        let cipher_key = Key::from(*key.expose_secret());
        self.cipher = Some(XChaCha20Poly1305::new(&cipher_key));
        self
    }

    /// Create the backing table if it does not exist, and add the `subject_id`
    /// column if an older (M5.1) table predates it (both idempotent).
    ///
    /// # Errors
    /// [`PostgresError::Database`] if the DDL fails.
    pub async fn ensure_schema(&self) -> Result<(), PostgresError> {
        let create = format!(
            "CREATE TABLE IF NOT EXISTS {} (\
                 key BYTEA PRIMARY KEY, \
                 value BYTEA, \
                 written_nanos INT8 NOT NULL, \
                 tombstoned BOOL NOT NULL DEFAULT FALSE, \
                 tombstone_origin TEXT, \
                 subject_id TEXT\
             )",
            self.table
        );
        sqlx::query(&create)
            .execute(&self.pool)
            .await
            .map_err(PostgresError::Database)?;
        let alter = format!(
            "ALTER TABLE {} ADD COLUMN IF NOT EXISTS subject_id TEXT",
            self.table
        );
        sqlx::query(&alter)
            .execute(&self.pool)
            .await
            .map_err(PostgresError::Database)?;
        Ok(())
    }

    /// The current write-time as nanoseconds, clamped into `i64` (real clock
    /// readings are well within range; far-future saturates).
    fn written_nanos(&self) -> i64 {
        i64::try_from(self.clock.now().wall_clock.as_nanos()).unwrap_or(i64::MAX)
    }

    /// GDPR Art. 17 — like [`create`](Backend::create), but tags the row with
    /// `subject` so it can be erased natively by [`erase_subject`](Self::erase_subject).
    /// (Plain `create` leaves `subject_id` NULL.) Encrypts the value if a key is set.
    ///
    /// # Errors
    /// [`PostgresError::AlreadyExists`] if the key is occupied; otherwise a
    /// [`PostgresError::Database`] or [`PostgresError::Crypto`].
    pub async fn create_for_subject(
        &self,
        key: &[u8],
        value: Vec<u8>,
        subject: &DataSubjectId,
    ) -> Result<(), PostgresError> {
        let value = encrypt_value(self.cipher.as_ref(), value)?;
        let sql = format!(
            "INSERT INTO {} (key, value, written_nanos, tombstoned, subject_id) \
             VALUES ($1, $2, $3, FALSE, $4) ON CONFLICT (key) DO NOTHING",
            self.table
        );
        let result = sqlx::query(&sql)
            .bind(key.to_vec())
            .bind(value)
            .bind(self.written_nanos())
            .bind(subject.as_str().to_owned())
            .execute(&self.pool)
            .await
            .map_err(PostgresError::Database)?;
        if result.rows_affected() == 0 {
            return Err(PostgresError::AlreadyExists);
        }
        Ok(())
    }

    /// GDPR Art. 17 — erase every row tagged with `subject` (one indexed hard
    /// delete). Returns the number of rows removed; idempotent (a second call
    /// returns 0).
    ///
    /// # Errors
    /// [`PostgresError::Database`] if the delete fails.
    pub async fn erase_subject(&self, subject: &DataSubjectId) -> Result<usize, PostgresError> {
        let sql = format!("DELETE FROM {} WHERE subject_id = $1", self.table);
        let result = sqlx::query(&sql)
            .bind(subject.as_str().to_owned())
            .execute(&self.pool)
            .await
            .map_err(PostgresError::Database)?;
        Ok(usize::try_from(result.rows_affected()).unwrap_or(usize::MAX))
    }
}

impl<C: Clock + Send + Sync> Backend for PostgresBackend<C> {
    type Error = PostgresError;

    fn create(
        &self,
        key: &[u8],
        value: Vec<u8>,
    ) -> impl Future<Output = Result<(), PostgresError>> + Send {
        let pool = self.pool.clone();
        let cipher = self.cipher.clone();
        let key = key.to_vec();
        let written = self.written_nanos();
        // `ON CONFLICT DO NOTHING`: an occupied slot (live or tombstoned) yields
        // zero affected rows → `AlreadyExists` (purge to reuse the key).
        let sql = format!(
            "INSERT INTO {} (key, value, written_nanos, tombstoned) \
             VALUES ($1, $2, $3, FALSE) ON CONFLICT (key) DO NOTHING",
            self.table
        );
        async move {
            let value = encrypt_value(cipher.as_ref(), value)?;
            let result = sqlx::query(&sql)
                .bind(key)
                .bind(value)
                .bind(written)
                .execute(&pool)
                .await
                .map_err(PostgresError::Database)?;
            if result.rows_affected() == 0 {
                return Err(PostgresError::AlreadyExists);
            }
            Ok(())
        }
    }

    fn read(
        &self,
        key: &[u8],
    ) -> impl Future<Output = Result<Option<Vec<u8>>, PostgresError>> + Send {
        let pool = self.pool.clone();
        let cipher = self.cipher.clone();
        let key = key.to_vec();
        let sql = format!(
            "SELECT value FROM {} WHERE key = $1 AND NOT tombstoned",
            self.table
        );
        async move {
            let row = sqlx::query(&sql)
                .bind(key)
                .fetch_optional(&pool)
                .await
                .map_err(PostgresError::Database)?;
            match row {
                Some(row) => {
                    let stored = row
                        .try_get::<Vec<u8>, _>("value")
                        .map_err(PostgresError::Database)?;
                    Ok(Some(decrypt_value(cipher.as_ref(), stored)?))
                }
                None => Ok(None),
            }
        }
    }

    fn update(
        &self,
        key: &[u8],
        value: Vec<u8>,
    ) -> impl Future<Output = Result<(), PostgresError>> + Send {
        let pool = self.pool.clone();
        let cipher = self.cipher.clone();
        let key = key.to_vec();
        let written = self.written_nanos();
        let sql = format!(
            "UPDATE {} SET value = $2, written_nanos = $3 WHERE key = $1 AND NOT tombstoned",
            self.table
        );
        async move {
            let value = encrypt_value(cipher.as_ref(), value)?;
            let result = sqlx::query(&sql)
                .bind(key)
                .bind(value)
                .bind(written)
                .execute(&pool)
                .await
                .map_err(PostgresError::Database)?;
            if result.rows_affected() == 0 {
                return Err(PostgresError::NotFound);
            }
            Ok(())
        }
    }

    fn delete(&self, key: &[u8]) -> impl Future<Output = Result<(), PostgresError>> + Send {
        let pool = self.pool.clone();
        let key = key.to_vec();
        let sql = format!("DELETE FROM {} WHERE key = $1", self.table);
        async move {
            sqlx::query(&sql)
                .bind(key)
                .execute(&pool)
                .await
                .map_err(PostgresError::Database)?;
            Ok(())
        }
    }

    fn paginate(
        &self,
        start: Option<&[u8]>,
        limit: usize,
    ) -> impl Future<Output = Result<Page, PostgresError>> + Send {
        let pool = self.pool.clone();
        let cipher = self.cipher.clone();
        let start = start.map(<[u8]>::to_vec);
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let sql = format!(
            "SELECT key, value FROM {} \
             WHERE NOT tombstoned AND ($1::bytea IS NULL OR key >= $1) \
             ORDER BY key ASC LIMIT $2",
            self.table
        );
        async move {
            let rows = sqlx::query(&sql)
                .bind(start)
                .bind(limit)
                .fetch_all(&pool)
                .await
                .map_err(PostgresError::Database)?;
            let mut entries = Vec::with_capacity(rows.len());
            for row in rows {
                let key = row
                    .try_get::<Vec<u8>, _>("key")
                    .map_err(PostgresError::Database)?;
                let stored = row
                    .try_get::<Vec<u8>, _>("value")
                    .map_err(PostgresError::Database)?;
                entries.push((key, decrypt_value(cipher.as_ref(), stored)?));
            }
            Ok(Page::new(entries))
        }
    }
}

impl<C: Clock + Send + Sync> ErasableBackend for PostgresBackend<C> {
    fn soft_delete(
        &self,
        key: &[u8],
        origin: OriginSnapshot,
    ) -> impl Future<Output = Result<(), PostgresError>> + Send {
        let pool = self.pool.clone();
        let key = key.to_vec();
        let origin_text = origin_to_text(&origin);
        // Tombstone only live rows; the value is dropped, the attribution kept.
        let sql = format!(
            "UPDATE {} SET tombstoned = TRUE, value = NULL, tombstone_origin = $2 \
             WHERE key = $1 AND NOT tombstoned",
            self.table
        );
        async move {
            sqlx::query(&sql)
                .bind(key)
                .bind(origin_text)
                .execute(&pool)
                .await
                .map_err(PostgresError::Database)?;
            Ok(())
        }
    }

    fn purge(&self, keys: &[&[u8]]) -> impl Future<Output = Result<(), PostgresError>> + Send {
        let pool = self.pool.clone();
        let keys: Vec<Vec<u8>> = keys.iter().map(|key| key.to_vec()).collect();
        let sql = format!("DELETE FROM {} WHERE key = ANY($1)", self.table);
        async move {
            sqlx::query(&sql)
                .bind(keys)
                .execute(&pool)
                .await
                .map_err(PostgresError::Database)?;
            Ok(())
        }
    }

    fn tombstone(
        &self,
        key: &[u8],
    ) -> impl Future<Output = Result<Option<Tombstone>, PostgresError>> + Send {
        let pool = self.pool.clone();
        let key = key.to_vec();
        let sql = format!(
            "SELECT tombstone_origin FROM {} WHERE key = $1 AND tombstoned",
            self.table
        );
        async move {
            let row = sqlx::query(&sql)
                .bind(key)
                .fetch_optional(&pool)
                .await
                .map_err(PostgresError::Database)?;
            match row {
                Some(row) => {
                    let text = row
                        .try_get::<Option<String>, _>("tombstone_origin")
                        .map_err(PostgresError::Database)?;
                    Ok(Some(Tombstone::new(origin_from_text(text.as_deref()))))
                }
                None => Ok(None),
            }
        }
    }
}

impl<C: Clock + Send + Sync> RetentionBackend for PostgresBackend<C> {
    fn apply_retention(
        &self,
        now: TrustedInstant,
        policy: RetentionPolicy,
    ) -> impl Future<Output = Result<usize, PostgresError>> + Send {
        let pool = self.pool.clone();
        // Cutoff = now - max_age (safe math); rows written before it are expired.
        let max_age_nanos = i128::try_from(policy.max_age().as_nanos()).unwrap_or(i128::MAX);
        let cutoff_i128 = now
            .wall_clock
            .as_nanos()
            .checked_sub(max_age_nanos)
            .unwrap_or(i128::MIN);
        let cutoff = i64::try_from(cutoff_i128).unwrap_or(i64::MIN);
        let sql = format!(
            "UPDATE {} SET tombstoned = TRUE, value = NULL, tombstone_origin = $2 \
             WHERE NOT tombstoned AND written_nanos < $1",
            self.table
        );
        async move {
            let result = sqlx::query(&sql)
                .bind(cutoff)
                .bind(SYSTEM_ORIGIN)
                .execute(&pool)
                .await
                .map_err(PostgresError::Database)?;
            Ok(usize::try_from(result.rows_affected()).unwrap_or(usize::MAX))
        }
    }
}

/// AEAD-encrypt `plaintext` for at-rest storage as `nonce ‖ ciphertext`, or
/// pass it through unchanged when no key is configured. A fresh random nonce is
/// drawn per call (XChaCha20Poly1305's 24-byte nonce is safe to randomize).
fn encrypt_value(
    cipher: Option<&XChaCha20Poly1305>,
    plaintext: Vec<u8>,
) -> Result<Vec<u8>, PostgresError> {
    let Some(cipher) = cipher else {
        return Ok(plaintext);
    };
    let mut nonce_bytes = [0u8; NONCE_LEN];
    getrandom::getrandom(&mut nonce_bytes).map_err(|_| PostgresError::Crypto)?;
    let nonce = XNonce::from(nonce_bytes);
    let ciphertext = cipher
        .encrypt(&nonce, plaintext.as_slice())
        .map_err(|_| PostgresError::Crypto)?;
    let mut stored = Vec::with_capacity(NONCE_LEN.saturating_add(ciphertext.len()));
    stored.extend_from_slice(&nonce_bytes);
    stored.extend_from_slice(&ciphertext);
    Ok(stored)
}

/// Reverse [`encrypt_value`]: split the nonce and decrypt, or pass through when
/// no key is configured. A wrong key or corrupt blob yields [`PostgresError::Crypto`].
fn decrypt_value(
    cipher: Option<&XChaCha20Poly1305>,
    stored: Vec<u8>,
) -> Result<Vec<u8>, PostgresError> {
    let Some(cipher) = cipher else {
        return Ok(stored);
    };
    if stored.len() < NONCE_LEN {
        return Err(PostgresError::Crypto);
    }
    let (nonce_bytes, ciphertext) = stored.split_at(NONCE_LEN);
    let nonce = XNonce::from_slice(nonce_bytes);
    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| PostgresError::Crypto)
}

/// Encode an [`OriginSnapshot`] as the stored `tombstone_origin` text.
fn origin_to_text(origin: &OriginSnapshot) -> String {
    match origin.principal() {
        Some(principal) => principal.as_str().to_string(),
        None => SYSTEM_ORIGIN.to_string(),
    }
}

/// Decode a stored `tombstone_origin` back into an [`OriginSnapshot`].
fn origin_from_text(text: Option<&str>) -> OriginSnapshot {
    match text {
        None | Some(SYSTEM_ORIGIN) => OriginSnapshot::System,
        Some(principal) => OriginSnapshot::Principal(PrincipalId::new(principal)),
    }
}

/// Why a PostgreSQL backend operation failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum PostgresError {
    /// `create` was called on a key that already exists (live or tombstoned).
    AlreadyExists,
    /// `update` was called on a key with no live value.
    NotFound,
    /// Encryption-at-rest failed: nonce generation, AEAD seal/open, or a wrong
    /// key / corrupt ciphertext on read.
    Crypto,
    /// An underlying database error.
    ///
    /// This variant exposes `sqlx::Error` directly (this crate is the owner of
    /// the `sqlx` dependency). The crate's API therefore tracks `sqlx`'s version
    /// — a `sqlx` major/minor bump is a breaking change here — consistent with
    /// the `PgPool` the constructor already accepts.
    Database(sqlx::Error),
}

impl core::fmt::Display for PostgresError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            PostgresError::AlreadyExists => f.write_str("key already exists"),
            PostgresError::NotFound => f.write_str("key not found"),
            PostgresError::Crypto => f.write_str("encryption-at-rest operation failed"),
            PostgresError::Database(error) => write!(f, "database error: {error}"),
        }
    }
}

impl core::error::Error for PostgresError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            PostgresError::Database(error) => Some(error),
            PostgresError::AlreadyExists | PostgresError::NotFound | PostgresError::Crypto => None,
        }
    }
}

// Pure crypto-layer tests — no database, run on every `cargo test` (the
// DB-backed behaviour is covered by the env-gated integration tests).
#[cfg(test)]
mod tests {
    use super::{Key, KeyInit, PostgresError, XChaCha20Poly1305, decrypt_value, encrypt_value};

    fn cipher(byte: u8) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new(&Key::from([byte; 32]))
    }

    #[test]
    fn encrypt_then_decrypt_round_trips() {
        let c = cipher(9);
        let sealed = encrypt_value(Some(&c), b"sensitive".to_vec()).unwrap();
        assert_ne!(sealed, b"sensitive");
        assert!(sealed.len() > b"sensitive".len()); // nonce + tag overhead
        assert_eq!(decrypt_value(Some(&c), sealed).unwrap(), b"sensitive");
    }

    #[test]
    fn distinct_nonces_make_ciphertexts_differ() {
        let c = cipher(9);
        let a = encrypt_value(Some(&c), b"same".to_vec()).unwrap();
        let b = encrypt_value(Some(&c), b"same".to_vec()).unwrap();
        assert_ne!(a, b); // fresh random nonce each time
    }

    #[test]
    fn no_key_passes_through_unchanged() {
        assert_eq!(encrypt_value(None, b"x".to_vec()).unwrap(), b"x");
        assert_eq!(decrypt_value(None, b"x".to_vec()).unwrap(), b"x");
    }

    #[test]
    fn a_different_key_cannot_decrypt() {
        let sealed = encrypt_value(Some(&cipher(1)), b"secret".to_vec()).unwrap();
        assert!(matches!(
            decrypt_value(Some(&cipher(2)), sealed),
            Err(PostgresError::Crypto)
        ));
    }

    #[test]
    fn a_too_short_blob_is_rejected() {
        assert!(matches!(
            decrypt_value(Some(&cipher(1)), vec![0u8; 5]),
            Err(PostgresError::Crypto)
        ));
    }
}
