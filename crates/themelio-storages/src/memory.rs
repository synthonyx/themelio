//! In-memory CRUDP [`Backend`] with GDPR erasure ([`ErasableBackend`]) and
//! age-based retention ([`RetentionBackend`]).
//!
//! A `BTreeMap` behind a `std::sync::Mutex` — ordered keys give deterministic
//! pagination, and the critical sections never `.await`, so the operation
//! futures stay `Send`. For tests and cache-tier modules; not durable.
//!
//! Each slot is an [`Entry`](self): a live value (with its write-time, for
//! retention) or a [`Tombstone`] left by a soft delete. The backend is generic
//! over its [`Clock`](themelio_foundation::time::Clock); [`MemoryBackend::new`](crate::memory::MemoryBackend::new) uses [`NoClock`](crate::memory::NoClock) (retention is a
//! no-op), [`MemoryBackend::with_clock`](crate::memory::MemoryBackend::with_clock) injects a real clock (ADR 0009/0010).

use core::future::Future;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Mutex;

use themelio_foundation::compliance::RetentionPolicy;
use themelio_foundation::origin::OriginSnapshot;
use themelio_foundation::time::{Clock, MonotonicNanos, Traceability, TrustedInstant, WallClock};

use crate::{Backend, ErasableBackend, Page, RetentionBackend, Tombstone};

/// The default clock for a [`MemoryBackend`] that does not need retention: it
/// reports a far-future instant, so every entry's age is negative and
/// [`apply_retention`](RetentionBackend::apply_retention) is a safe no-op.
///
/// It exists only as the retention no-op default — **do not use it as an audit
/// clock**, since its `now()` is a far-future, [`Unverified`](Traceability)
/// instant.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoClock;

impl Clock for NoClock {
    fn now(&self) -> TrustedInstant {
        TrustedInstant::new(
            WallClock::from_nanos(i128::MAX),
            MonotonicNanos::from_nanos(u64::MAX),
            Traceability::Unverified,
        )
    }
}

/// A slot in the store: a live value with its write-time, or a tombstone.
enum Entry {
    Live {
        value: Vec<u8>,
        written: TrustedInstant,
    },
    Tombstoned(Tombstone),
}

/// An in-memory CRUDP backend with erasure and retention, generic over the
/// [`Clock`] that stamps write-times.
pub struct MemoryBackend<C = NoClock> {
    map: Mutex<BTreeMap<Vec<u8>, Entry>>,
    clock: C,
}

impl MemoryBackend<NoClock> {
    /// An empty backend with no real clock — retention is a no-op (use
    /// [`with_clock`](MemoryBackend::with_clock) for age-based retention).
    #[must_use]
    pub fn new() -> Self {
        Self {
            map: Mutex::new(BTreeMap::new()),
            clock: NoClock,
        }
    }
}

impl Default for MemoryBackend<NoClock> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: Clock + Send + Sync> MemoryBackend<C> {
    /// An empty backend that stamps write-times from `clock` — enabling
    /// age-based retention.
    #[must_use]
    pub fn with_clock(clock: C) -> Self {
        Self {
            map: Mutex::new(BTreeMap::new()),
            clock,
        }
    }
}

/// Why an in-memory operation failed.
#[derive(Debug)]
#[non_exhaustive]
pub enum MemoryError {
    /// `create` was called on a key that already exists (live or tombstoned).
    AlreadyExists,
    /// `update` was called on a key with no live value.
    NotFound,
    /// The backing lock was poisoned by a panic in another holder.
    Poisoned,
}

impl fmt::Display for MemoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MemoryError::AlreadyExists => f.write_str("key already exists"),
            MemoryError::NotFound => f.write_str("key not found"),
            MemoryError::Poisoned => f.write_str("backend lock poisoned"),
        }
    }
}

impl std::error::Error for MemoryError {}

impl<C: Clock + Send + Sync> Backend for MemoryBackend<C> {
    type Error = MemoryError;

    fn create(
        &self,
        key: &[u8],
        value: Vec<u8>,
    ) -> impl Future<Output = Result<(), MemoryError>> + Send {
        let key = key.to_vec();
        let written = self.clock.now();
        async move {
            let mut map = self.map.lock().map_err(|_| MemoryError::Poisoned)?;
            if map.contains_key(&key) {
                return Err(MemoryError::AlreadyExists);
            }
            map.insert(key, Entry::Live { value, written });
            Ok(())
        }
    }

    fn read(
        &self,
        key: &[u8],
    ) -> impl Future<Output = Result<Option<Vec<u8>>, MemoryError>> + Send {
        let key = key.to_vec();
        async move {
            let map = self.map.lock().map_err(|_| MemoryError::Poisoned)?;
            Ok(match map.get(&key) {
                Some(Entry::Live { value, .. }) => Some(value.clone()),
                Some(Entry::Tombstoned(_)) | None => None,
            })
        }
    }

    fn update(
        &self,
        key: &[u8],
        value: Vec<u8>,
    ) -> impl Future<Output = Result<(), MemoryError>> + Send {
        let key = key.to_vec();
        let written = self.clock.now();
        async move {
            let mut map = self.map.lock().map_err(|_| MemoryError::Poisoned)?;
            if !matches!(map.get(&key), Some(Entry::Live { .. })) {
                return Err(MemoryError::NotFound);
            }
            map.insert(key, Entry::Live { value, written });
            Ok(())
        }
    }

    fn delete(&self, key: &[u8]) -> impl Future<Output = Result<(), MemoryError>> + Send {
        let key = key.to_vec();
        async move {
            let mut map = self.map.lock().map_err(|_| MemoryError::Poisoned)?;
            map.remove(&key);
            Ok(())
        }
    }

    fn paginate(
        &self,
        start: Option<&[u8]>,
        limit: usize,
    ) -> impl Future<Output = Result<Page, MemoryError>> + Send {
        let start = start.map(<[u8]>::to_vec);
        async move {
            let map = self.map.lock().map_err(|_| MemoryError::Poisoned)?;
            let entries = map
                .iter()
                .filter(|(key, _)| start.as_deref().is_none_or(|from| key.as_slice() >= from))
                .filter_map(|(key, entry)| match entry {
                    Entry::Live { value, .. } => Some((key.clone(), value.clone())),
                    Entry::Tombstoned(_) => None,
                })
                .take(limit)
                .collect();
            Ok(Page::new(entries))
        }
    }
}

impl<C: Clock + Send + Sync> ErasableBackend for MemoryBackend<C> {
    fn soft_delete(
        &self,
        key: &[u8],
        origin: OriginSnapshot,
    ) -> impl Future<Output = Result<(), MemoryError>> + Send {
        let key = key.to_vec();
        async move {
            let mut map = self.map.lock().map_err(|_| MemoryError::Poisoned)?;
            // Tombstone only live data; already-tombstoned keeps its original
            // attribution, an absent key is a no-op. All idempotent.
            if matches!(map.get(&key), Some(Entry::Live { .. })) {
                map.insert(key, Entry::Tombstoned(Tombstone::new(origin)));
            }
            Ok(())
        }
    }

    fn purge(&self, keys: &[&[u8]]) -> impl Future<Output = Result<(), MemoryError>> + Send {
        let keys: Vec<Vec<u8>> = keys.iter().map(|key| key.to_vec()).collect();
        async move {
            let mut map = self.map.lock().map_err(|_| MemoryError::Poisoned)?;
            for key in &keys {
                map.remove(key);
            }
            Ok(())
        }
    }

    fn tombstone(
        &self,
        key: &[u8],
    ) -> impl Future<Output = Result<Option<Tombstone>, MemoryError>> + Send {
        let key = key.to_vec();
        async move {
            let map = self.map.lock().map_err(|_| MemoryError::Poisoned)?;
            Ok(match map.get(&key) {
                Some(Entry::Tombstoned(tombstone)) => Some(tombstone.clone()),
                Some(Entry::Live { .. }) | None => None,
            })
        }
    }
}

impl<C: Clock + Send + Sync> RetentionBackend for MemoryBackend<C> {
    async fn apply_retention(
        &self,
        now: TrustedInstant,
        policy: RetentionPolicy,
    ) -> Result<usize, MemoryError> {
        let mut map = self.map.lock().map_err(|_| MemoryError::Poisoned)?;
        // Collect expired live keys first to avoid mutating while iterating.
        let expired: Vec<Vec<u8>> = map
            .iter()
            .filter_map(|(key, entry)| match entry {
                Entry::Live { written, .. } if policy.is_expired(now, *written) => {
                    Some(key.clone())
                }
                _ => None,
            })
            .collect();
        let swept = expired.len();
        for key in expired {
            // The data is removed; a system-attributed tombstone records that
            // retention did it (ADR 0010).
            map.insert(
                key,
                Entry::Tombstoned(Tombstone::new(OriginSnapshot::System)),
            );
        }
        Ok(swept)
    }
}
