//! Compliance proof: hard erasure / `purge` (ADR 0009).
//!
//! Referenced by `docs/compliance.md`:
//!   - GDPR Art. 17 — right to erasure: `purge` over a key set removes the data
//!     and any tombstones, leaving no trace. (The subject→keys index is the
//!     product's; backend-native `erase_subject` is the Postgres story, M5.)

#![cfg(feature = "memory")]

use themelio_foundation::origin::OriginSnapshot;
use themelio_storages::memory::MemoryBackend;
use themelio_storages::{Backend, ErasableBackend};

#[tokio::test]
async fn purge_removes_live_and_tombstoned_keys_without_trace() {
    let backend = MemoryBackend::new();
    backend.create(b"a", b"1".to_vec()).await.unwrap();
    backend.create(b"b", b"2".to_vec()).await.unwrap();
    backend
        .soft_delete(b"b", OriginSnapshot::System)
        .await
        .unwrap();

    // Erase a live key and a tombstoned key.
    let keys: [&[u8]; 2] = [b"a", b"b"];
    backend.purge(&keys).await.unwrap();

    assert_eq!(backend.read(b"a").await.unwrap(), None);
    assert_eq!(backend.tombstone(b"b").await.unwrap(), None); // tombstone gone too
    assert!(backend.paginate(None, 10).await.unwrap().entries.is_empty());

    // A purged key is fully gone, so the slot can be reused.
    backend.create(b"a", b"3".to_vec()).await.unwrap();
    assert_eq!(backend.read(b"a").await.unwrap(), Some(b"3".to_vec()));
}

#[tokio::test]
async fn purge_is_idempotent_over_absent_keys() {
    let backend = MemoryBackend::new();
    backend.create(b"x", b"1".to_vec()).await.unwrap();
    let keys: [&[u8]; 2] = [b"x", b"never"];
    backend.purge(&keys).await.unwrap();
    backend.purge(&keys).await.unwrap(); // idempotent
    assert_eq!(backend.read(b"x").await.unwrap(), None);
}
