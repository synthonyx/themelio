//! Compliance proof: soft-delete tombstones + attribution (ADR 0009).
//!
//! Referenced by `docs/compliance.md`:
//!   - GDPR Art. 5(1)(e) — soft-delete removes the personal data from the active
//!     view while preserving the record that it was deleted.
//!   - GDPR Art. 30 — the tombstone records *who* deleted (origin attribution).
#![cfg(feature = "memory")]

use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_storages::memory::{MemoryBackend, MemoryError};
use themelio_storages::{Backend, ErasableBackend, Tombstone};

#[tokio::test]
async fn soft_delete_hides_value_but_records_origin() {
    let backend = MemoryBackend::new();
    backend
        .create(b"alice", b"personal".to_vec())
        .await
        .unwrap();

    let origin = OriginSnapshot::Principal(PrincipalId::new("user:dpo"));
    backend.soft_delete(b"alice", origin.clone()).await.unwrap();

    // Art. 5(1)(e): the value is gone from the active view.
    assert_eq!(backend.read(b"alice").await.unwrap(), None);
    assert!(backend.paginate(None, 10).await.unwrap().entries.is_empty());

    // Art. 30: but the deletion — and who did it — is retained.
    assert_eq!(
        backend.tombstone(b"alice").await.unwrap(),
        Some(Tombstone::new(origin)),
    );
}

#[tokio::test]
async fn create_and_update_respect_a_tombstoned_slot() {
    let backend = MemoryBackend::new();
    backend.create(b"k", b"v".to_vec()).await.unwrap();
    backend
        .soft_delete(b"k", OriginSnapshot::System)
        .await
        .unwrap();

    // The slot is occupied by the tombstone — re-create is rejected (purge first).
    assert!(matches!(
        backend.create(b"k", b"v2".to_vec()).await,
        Err(MemoryError::AlreadyExists)
    ));
    // No live value, so update has nothing to replace.
    assert!(matches!(
        backend.update(b"k", b"v2".to_vec()).await,
        Err(MemoryError::NotFound)
    ));
}

#[tokio::test]
async fn soft_delete_is_idempotent_and_keeps_first_attribution() {
    let backend = MemoryBackend::new();

    // Absent key: no-op, no tombstone minted for data that never existed.
    backend
        .soft_delete(b"ghost", OriginSnapshot::System)
        .await
        .unwrap();
    assert_eq!(backend.tombstone(b"ghost").await.unwrap(), None);

    // Live → tombstoned; a second soft-delete keeps the original attribution.
    backend.create(b"k", b"v".to_vec()).await.unwrap();
    let first = OriginSnapshot::Principal(PrincipalId::new("user:a"));
    backend.soft_delete(b"k", first.clone()).await.unwrap();
    backend
        .soft_delete(b"k", OriginSnapshot::Principal(PrincipalId::new("user:b")))
        .await
        .unwrap();
    assert_eq!(
        backend.tombstone(b"k").await.unwrap(),
        Some(Tombstone::new(first)),
    );
}
