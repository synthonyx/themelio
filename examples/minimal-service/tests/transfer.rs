//! The M3 definition-of-done demo-as-test: a minimal service composes an RTM
//! and runs —
//! dispatch reads the clock, mutates storage with safe math, records audit.

use std::sync::atomic::{AtomicU64, Ordering};

use minimal_service::{GetBalance, Ledger, Transfer};
use themelio::audit::FileAuditLogger;
use themelio::clock::SystemClock;
use themelio::foundation::correlation::CorrelationId;
use themelio::foundation::error::DispatchError;
use themelio::foundation::origin::{BaseOrigin, PrincipalId};
use themelio::runtime::{Runtime, RuntimeBuilder};
use themelio::storage::Backend;
use themelio::storage_memory::MemoryBackend;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_path() -> std::path::PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "minimal-service-test-{}-{n}.audit",
        std::process::id()
    ))
}

async fn setup() -> (Runtime<Ledger>, std::path::PathBuf, BaseOrigin<PrincipalId>) {
    let path = temp_path();
    let backend = MemoryBackend::new();
    backend
        .create(b"alice", 100u64.to_le_bytes().to_vec())
        .await
        .unwrap();
    backend
        .create(b"bob", 0u64.to_le_bytes().to_vec())
        .await
        .unwrap();
    let runtime = RuntimeBuilder::new(
        SystemClock::new(),
        FileAuditLogger::open(&path).unwrap(),
        Ledger::new(backend),
    )
    .build()
    .await
    .unwrap();
    let origin = BaseOrigin::User {
        principal: PrincipalId::new("user:alice"),
        correlation_id: CorrelationId::from_bytes([7u8; 16]),
    };
    (runtime, path, origin)
}

#[tokio::test]
async fn transfer_moves_funds_and_records_audit() {
    let (runtime, path, origin) = setup().await;

    let entry = runtime
        .call(
            &origin,
            Transfer {
                from: "alice".into(),
                to: "bob".into(),
                amount: 30,
            },
        )
        .await
        .expect("transfer");
    assert_eq!(entry.sequence, 0, "first audit entry is the genesis");

    let alice = runtime
        .call(
            &origin,
            GetBalance {
                account: "alice".into(),
            },
        )
        .await
        .expect("balance");
    let bob = runtime
        .call(
            &origin,
            GetBalance {
                account: "bob".into(),
            },
        )
        .await
        .expect("balance");
    assert_eq!(alice, 70);
    assert_eq!(bob, 30);

    runtime.shutdown().await.expect("shutdown");
    std::fs::remove_file(&path).ok();
}

#[tokio::test]
async fn insufficient_funds_is_rejected_and_balances_unchanged() {
    let (runtime, path, origin) = setup().await;

    let result = runtime
        .call(
            &origin,
            Transfer {
                from: "alice".into(),
                to: "bob".into(),
                amount: 999,
            },
        )
        .await;
    match result {
        Err(DispatchError::Module { module, .. }) => assert_eq!(module, "ledger"),
        other => panic!("expected a ledger Module error, got {other:?}"),
    }

    // The early return left storage untouched.
    let alice = runtime
        .call(
            &origin,
            GetBalance {
                account: "alice".into(),
            },
        )
        .await
        .expect("balance");
    let bob = runtime
        .call(
            &origin,
            GetBalance {
                account: "bob".into(),
            },
        )
        .await
        .expect("balance");
    assert_eq!(alice, 100);
    assert_eq!(bob, 0);

    runtime.shutdown().await.expect("shutdown");
    std::fs::remove_file(&path).ok();
}
