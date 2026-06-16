#![cfg(feature = "memory")]
//! CRUDP behaviour of the in-memory backend.

use themelio_storages::Backend;
use themelio_storages::memory::{MemoryBackend, MemoryError};

#[tokio::test]
async fn create_read_update_delete_round_trip() {
    let backend = MemoryBackend::new();

    backend.create(b"k1", b"v1".to_vec()).await.unwrap();
    assert_eq!(backend.read(b"k1").await.unwrap(), Some(b"v1".to_vec()));

    // create on an existing key is rejected.
    assert!(matches!(
        backend.create(b"k1", b"x".to_vec()).await,
        Err(MemoryError::AlreadyExists)
    ));

    // update replaces; update on an absent key is rejected.
    backend.update(b"k1", b"v2".to_vec()).await.unwrap();
    assert_eq!(backend.read(b"k1").await.unwrap(), Some(b"v2".to_vec()));
    assert!(matches!(
        backend.update(b"missing", b"x".to_vec()).await,
        Err(MemoryError::NotFound)
    ));

    // delete is idempotent.
    backend.delete(b"k1").await.unwrap();
    backend.delete(b"k1").await.unwrap();
    assert_eq!(backend.read(b"k1").await.unwrap(), None);
}

#[tokio::test]
async fn paginate_is_ordered_and_bounded() {
    let backend = MemoryBackend::new();
    for key in [b"a", b"b", b"c", b"d"] {
        backend.create(key, key.to_vec()).await.unwrap();
    }

    let page = backend.paginate(None, 2).await.unwrap();
    assert_eq!(
        page.entries,
        vec![
            (b"a".to_vec(), b"a".to_vec()),
            (b"b".to_vec(), b"b".to_vec()),
        ]
    );

    // Start at a key and run past the end — bounded by what's there.
    let page = backend.paginate(Some(b"c"), 10).await.unwrap();
    assert_eq!(
        page.entries,
        vec![
            (b"c".to_vec(), b"c".to_vec()),
            (b"d".to_vec(), b"d".to_vec()),
        ]
    );
}
