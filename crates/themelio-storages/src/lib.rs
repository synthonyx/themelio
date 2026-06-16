//! Themelio runtime-tier storage.
//!
//! The async CRUDP [`Backend`] trait — create / read / update / delete /
//! paginate over opaque byte keys and values. **Executor-agnostic**: the
//! methods only return `impl Future + Send`, so this crate takes no
//! async-runtime dependency. Concrete backends are feature-gated modules of
//! this crate: [`memory`] (default) and [`postgres`].
//!
//! GDPR erasure is the separate [`ErasableBackend`] trait (ADR 0009):
//! soft-delete leaving a [`Tombstone`], and a hard `purge`. Age-based retention
//! is the [`RetentionBackend`] trait (ADR 0010): a backend with an injected
//! clock stamps write-times, and `apply_retention` sweeps expired entries. The
//! base [`Backend`] stays byte-pure and compliance-free; these layers are what
//! depend on the spine for attribution and policy.

#![deny(missing_docs)]

/// In-memory backend (`MemoryBackend`) — for tests and cache-tier modules.
#[cfg(feature = "memory")]
pub mod memory;
/// Durable PostgreSQL backend (`PostgresBackend`) — `sqlx`-backed, with
/// encryption-at-rest and subject erasure.
#[cfg(feature = "postgres")]
pub mod postgres;

use core::future::Future;

use themelio_foundation::compliance::RetentionPolicy;
use themelio_foundation::origin::OriginSnapshot;
use themelio_foundation::time::TrustedInstant;

/// A page of entries returned by [`Backend::paginate`].
///
/// `#[non_exhaustive]` so a pagination cursor (the "more after this key" token a
/// real backend will need) can be added as a field later without breaking
/// callers. Construct with [`Page::new`]; read the `entries` field directly.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Page {
    /// The `(key, value)` entries, in ascending key order.
    pub entries: Vec<(Vec<u8>, Vec<u8>)>,
}

impl Page {
    /// A page of `entries`.
    #[must_use]
    pub fn new(entries: Vec<(Vec<u8>, Vec<u8>)>) -> Self {
        Self { entries }
    }
}

/// Async CRUDP storage over opaque byte keys and values.
///
/// The backend has no serialization opinion — a higher layer maps domain types
/// to bytes. It is `Send + Sync` and returns `Send` futures, so one backend is
/// shareable across async tasks. The trait is **unsealed** (consumers may write
/// their own backends); adding a method to it is a minor-version-breaking
/// change, so new capabilities should prefer defaulted methods.
pub trait Backend: Send + Sync {
    /// The backend's failure type.
    type Error: core::error::Error + Send + Sync + 'static;

    /// Insert a new entry. Implementations reject a key that already exists.
    fn create(
        &self,
        key: &[u8],
        value: Vec<u8>,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// Read the value at `key`, or `None` if absent.
    fn read(&self, key: &[u8])
    -> impl Future<Output = Result<Option<Vec<u8>>, Self::Error>> + Send;

    /// Replace the value at an existing key. Implementations reject an absent key.
    fn update(
        &self,
        key: &[u8],
        value: Vec<u8>,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// Remove the entry at `key`. Idempotent — removing an absent key is `Ok`.
    fn delete(&self, key: &[u8]) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// Return up to `limit` entries in ascending key order, starting at the
    /// first key `>= start` (or the very beginning if `start` is `None`).
    fn paginate(
        &self,
        start: Option<&[u8]>,
        limit: usize,
    ) -> impl Future<Output = Result<Page, Self::Error>> + Send;
}

/// The record a [soft delete](ErasableBackend::soft_delete) leaves behind: the
/// personal data is gone, but *who* deleted it is retained for attribution
/// (GDPR Art. 30). The *when* and the full evidence live in the audit chain, not
/// here (ADR 0009).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Tombstone {
    /// Who performed the deletion.
    pub origin: OriginSnapshot,
}

impl Tombstone {
    /// A tombstone attributing the deletion to `origin`.
    ///
    /// Forward-evolution note: a future field (e.g. a deletion instant) will be
    /// added via an *additional* constructor that defaults it, not by widening
    /// this signature — so `new` stays non-breaking under `#[non_exhaustive]`.
    #[must_use]
    pub fn new(origin: OriginSnapshot) -> Self {
        Self { origin }
    }
}

/// GDPR erasure operations layered over a [`Backend`] (ADR 0009).
///
/// Two delete tiers: [`soft_delete`](ErasableBackend::soft_delete) removes a
/// key's value from the active view but leaves a [`Tombstone`] recording who
/// deleted it (Art. 5(1)(e) + Art. 30); [`purge`](ErasableBackend::purge)
/// hard-removes a key set *and* its tombstones, leaving no trace (Art. 17,
/// right to erasure). After a soft delete, the base `read`/`paginate` skip the
/// key; [`tombstone`](ErasableBackend::tombstone) exposes the record.
///
/// The backend is byte-opaque about subjects: `purge` takes a key set, and the
/// `DataSubjectId → keys` index is the consuming product's (a backend-native
/// `erase_subject` is the Postgres story). Unsealed like [`Backend`]; grow it
/// with defaulted methods.
pub trait ErasableBackend: Backend {
    /// Soft-delete `key`: remove its value from the active view, leaving a
    /// [`Tombstone`] attributed to `origin`. Idempotent.
    fn soft_delete(
        &self,
        key: &[u8],
        origin: OriginSnapshot,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// Hard-erase `keys` and any tombstones at them — no trace remains
    /// (Art. 17). Idempotent over absent keys.
    fn purge(&self, keys: &[&[u8]]) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// The [`Tombstone`] at `key` if it was soft-deleted, else `None`.
    fn tombstone(
        &self,
        key: &[u8],
    ) -> impl Future<Output = Result<Option<Tombstone>, Self::Error>> + Send;
}

/// Age-based retention over a [`Backend`] (ADR 0010; GDPR Art. 5(1)(e), storage
/// limitation).
///
/// `apply_retention` sweeps entries whose age (as of `now`) exceeds
/// `policy.max_age`, returning how many were removed. Whether an expired entry
/// is tombstoned or hard-erased is the implementation's choice;
/// `themelio-storage-memory` tombstones it (attributed to the system), so the
/// data is gone but the record that retention removed it remains. The backend
/// learns write-times from an injected [`Clock`](themelio_foundation::time::Clock)
/// (ADR 0010); a backend with no real clock never expires anything.
pub trait RetentionBackend: Backend {
    /// Sweep entries older than `policy.max_age` as of `now`; returns the count
    /// removed.
    fn apply_retention(
        &self,
        now: TrustedInstant,
        policy: RetentionPolicy,
    ) -> impl Future<Output = Result<usize, Self::Error>> + Send;
}
