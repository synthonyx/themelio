//! Runnable demo. `cargo run -p minimal-service`.

use minimal_service::{GetBalance, Ledger, Transfer};
use themelio::audit::FileAuditLogger;
use themelio::clock::SystemClock;
use themelio::foundation::correlation::CorrelationId;
use themelio::foundation::origin::{BaseOrigin, PrincipalId};
use themelio::runtime::RuntimeBuilder;
use themelio::storage::Backend;
use themelio::storage_memory::MemoryBackend;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::temp_dir().join(format!("minimal-service-{}.audit", std::process::id()));

    // Seed two accounts, then hand the backend to the module.
    let backend = MemoryBackend::new();
    backend
        .create(b"alice", 100u64.to_le_bytes().to_vec())
        .await?;
    backend.create(b"bob", 0u64.to_le_bytes().to_vec()).await?;

    // Compose the service: trusted clock + BLAKE3 audit sink + the ledger.
    let runtime = RuntimeBuilder::new(
        SystemClock::new(),
        FileAuditLogger::open(&path)?,
        Ledger::new(backend),
    )
    .build()
    .await?;

    let origin = BaseOrigin::User {
        principal: PrincipalId::new("user:alice"),
        correlation_id: CorrelationId::from_bytes([1u8; 16]),
    };

    let entry = runtime
        .call(
            &origin,
            Transfer {
                from: "alice".into(),
                to: "bob".into(),
                amount: 30,
            },
        )
        .await?;
    println!("transfer recorded at audit sequence {}", entry.sequence);

    let alice = runtime
        .call(
            &origin,
            GetBalance {
                account: "alice".into(),
            },
        )
        .await?;
    let bob = runtime
        .call(
            &origin,
            GetBalance {
                account: "bob".into(),
            },
        )
        .await?;
    println!("balances after transfer: alice={alice}, bob={bob}");

    runtime.shutdown().await?;
    std::fs::remove_file(&path).ok();
    Ok(())
}
