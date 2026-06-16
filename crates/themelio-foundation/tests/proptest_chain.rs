//! Compliance proof: audit-chain tamper detection at any position (ADR 0003/0004).
//!
//! Referenced by `docs/compliance.md` DORA Art. 32 — audit-log integrity: a
//! well-formed chain verifies, and tampering is detected wherever it occurs.
//!
//! Uses a deterministic in-test hasher (the chain logic is hasher-parametric);
//! the concrete BLAKE3 chain + durability are proven in `themelio-audit`.

use core::time::Duration;

use proptest::prelude::*;
use themelio_foundation::audit::{AuditEntry, AuditRecord, Hasher, verify_chain};
use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_foundation::time::{
    MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};

/// A deterministic 32-byte test hasher (four FNV-1a lanes) — enough to prove
/// linkage and tamper detection without a real hash primitive in the spine.
struct TestHasher;

impl Hasher for TestHasher {
    type Output = [u8; 32];

    fn hash(input: &[u8]) -> [u8; 32] {
        const OFFSETS: [u64; 4] = [
            0xcbf2_9ce4_8422_2325,
            0x8422_2325_cbf2_9ce4,
            0x0100_0000_01b3_0001,
            0xdead_beef_cafe_f00d,
        ];
        const PRIME: u64 = 0x0100_0000_01b3;
        let mut out = [0u8; 32];
        for (lane, &offset) in OFFSETS.iter().enumerate() {
            let mut h = offset;
            for &byte in input {
                h ^= u64::from(byte);
                h = h.wrapping_mul(PRIME);
            }
            let start = lane.wrapping_mul(8);
            let end = start.wrapping_add(8);
            out[start..end].copy_from_slice(&h.to_le_bytes());
        }
        out
    }
}

fn record(action: &str, tick: u64) -> AuditRecord {
    AuditRecord::new(
        TrustedInstant::new(
            WallClock::from_nanos(i128::from(tick)),
            MonotonicNanos::from_nanos(tick),
            Traceability::Synced {
                source: SyncSource::Ntp,
                max_divergence: Duration::from_micros(50),
            },
        ),
        OriginSnapshot::Principal(PrincipalId::new("user:alice")),
        CorrelationId::from_bytes([7u8; 16]),
        action,
    )
}

/// Build a well-formed chain from `actions` (non-empty), with strictly
/// increasing monotonic ticks so the chain is monotonic-regression-free.
fn build_chain(actions: &[String]) -> Vec<AuditEntry<TestHasher>> {
    let (first, rest) = actions.split_first().expect("non-empty");
    let mut tick: u64 = 0;
    let mut entries = vec![AuditEntry::<TestHasher>::genesis(record(first, tick))];
    for action in rest {
        tick = tick.wrapping_add(1);
        let prev = entries.last().expect("has previous entry");
        entries.push(AuditEntry::link(prev, record(action, tick)).expect("link within u64::MAX"));
    }
    entries
}

proptest! {
    // A well-formed chain always verifies.
    #[test]
    fn well_formed_chain_verifies(actions in prop::collection::vec("[a-z]{1,8}", 1..8)) {
        let entries = build_chain(&actions);
        prop_assert_eq!(verify_chain(&entries), Ok(()));
    }

    // Tampering any entry's sequence number is detected at any position
    // (including the tip) — the contiguity/genesis check covers the whole chain.
    #[test]
    fn sequence_tamper_at_any_position_is_detected(
        actions in prop::collection::vec("[a-z]{1,8}", 1..8),
        target in any::<prop::sample::Index>(),
    ) {
        let mut entries = build_chain(&actions);
        let index = target.index(entries.len());
        // Shift the sequence so it no longer matches its position.
        entries[index].sequence = entries[index].sequence.wrapping_add(1);
        prop_assert!(verify_chain(&entries).is_err());
    }

    // Tampering the *content* of any linked (non-tip) entry breaks the hash
    // link to the following entry and is detected.
    #[test]
    fn content_tamper_at_linked_position_is_detected(
        actions in prop::collection::vec("[a-z]{1,8}", 2..8),
        target in any::<prop::sample::Index>(),
    ) {
        let mut entries = build_chain(&actions);
        // A non-tip index: 0..len-1 (the tip's content is referenced by no
        // prev_hash — its integrity needs an external anchor, proven in
        // themelio-audit's persisted last-hash).
        let linked = entries.len().saturating_sub(1);
        let index = target.index(linked);
        entries[index].record.action = "escalate-privileges".into();
        prop_assert!(verify_chain(&entries).is_err());
    }
}
