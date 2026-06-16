//! Compliance proof: CRUDP invariants under arbitrary operation sequences
//! (ADR 0009). Referenced by `docs/compliance.md` GDPR Art. 5(1)(e).
//!
//! A reference model (`key → live value | tombstoned | absent`) is replayed
//! against the real backend; after every operation the backend's observable
//! state must match the model. A small key space forces collisions.

#![cfg(feature = "memory")]

use proptest::prelude::*;
use themelio_foundation::origin::OriginSnapshot;
use themelio_storages::memory::MemoryBackend;
use themelio_storages::{Backend, ErasableBackend};

#[derive(Debug, Clone)]
enum Op {
    Create(u8, u8),
    Update(u8, u8),
    Delete(u8),
    SoftDelete(u8),
    Purge(u8),
    Read(u8),
}

fn op_strategy() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0u8..4, any::<u8>()).prop_map(|(k, v)| Op::Create(k, v)),
        (0u8..4, any::<u8>()).prop_map(|(k, v)| Op::Update(k, v)),
        (0u8..4).prop_map(Op::Delete),
        (0u8..4).prop_map(Op::SoftDelete),
        (0u8..4).prop_map(Op::Purge),
        (0u8..4).prop_map(Op::Read),
    ]
}

// The model maps a key to `Some(value)` (live), `None` (tombstoned), or absent
// (no entry). `read` sees only live values; `create` is rejected while a slot is
// occupied (live or tombstoned).
type Model = std::collections::BTreeMap<u8, Option<u8>>;

fn expected_read(model: &Model, key: u8) -> Option<Vec<u8>> {
    model
        .get(&key)
        .and_then(|slot| slot.as_ref())
        .map(|v| vec![*v])
}

proptest! {
    #[test]
    fn backend_matches_reference_model(ops in proptest::collection::vec(op_strategy(), 0..60)) {
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        runtime.block_on(async {
            let backend = MemoryBackend::new();
            let mut model: Model = Model::new();

            for op in ops {
                match op {
                    Op::Create(k, v) => {
                        let occupied = model.contains_key(&k);
                        let result = backend.create(&[k], vec![v]).await;
                        prop_assert_eq!(result.is_ok(), !occupied);
                        if !occupied {
                            model.insert(k, Some(v));
                        }
                    }
                    Op::Update(k, v) => {
                        let result = backend.update(&[k], vec![v]).await;
                        if matches!(model.get(&k), Some(Some(_))) {
                            prop_assert!(result.is_ok());
                            model.insert(k, Some(v));
                        } else {
                            prop_assert!(result.is_err());
                        }
                    }
                    Op::Delete(k) => {
                        backend.delete(&[k]).await.unwrap();
                        model.remove(&k);
                    }
                    Op::SoftDelete(k) => {
                        backend.soft_delete(&[k], OriginSnapshot::System).await.unwrap();
                        if matches!(model.get(&k), Some(Some(_))) {
                            model.insert(k, None);
                        }
                    }
                    Op::Purge(k) => {
                        let keys: [&[u8]; 1] = [&[k]];
                        backend.purge(&keys).await.unwrap();
                        model.remove(&k);
                    }
                    Op::Read(k) => {
                        let got = backend.read(&[k]).await.unwrap();
                        prop_assert_eq!(got, expected_read(&model, k));
                    }
                }
            }

            // Final sweep: every key reads back its model's live value.
            for k in 0u8..4 {
                let got = backend.read(&[k]).await.unwrap();
                prop_assert_eq!(got, expected_read(&model, k));
            }
            Ok(())
        })?;
    }
}
