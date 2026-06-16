//! Compliance proof: audit entry + hash chain (ADR 0003, ADR 0004).
//!
//! Referenced by `docs/compliance.md`:
//!   - GDPR Art. 9   — audit-trail retrievability (re-serialisation).
//!   - GDPR Art. 30  — records of processing; first-entry hash initialised to zero.
//!   - DORA Art. 32  — audit-log integrity: deterministic encoding + hash chain.
//!   - NIS2 Art. 21  — risk-management auditable trail.
//!
//! The chain logic is hasher-parametric; these spine tests exercise it with a
//! deterministic in-test hasher. The concrete BLAKE3-backed chain and its
//! durability properties are proven in `themelio-audit` (`compliance_file_logger.rs`).

use core::time::Duration;

use themelio_foundation::audit::{AuditEntry, AuditRecord, ChainError, Hasher, verify_chain};
use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_foundation::time::{
    MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};

/// A deterministic 32-byte test hasher (four FNV-1a lanes). Not cryptographic —
/// sufficient to prove linkage and tamper-detection logic without pulling a
/// real hash primitive into the dependency-free spine's test deps.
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

fn record(action: &str, nanos: i128, monotonic: u64) -> AuditRecord {
    AuditRecord::new(
        TrustedInstant::new(
            WallClock::from_nanos(nanos),
            MonotonicNanos::from_nanos(monotonic),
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

fn chain() -> [AuditEntry<TestHasher>; 3] {
    let g = AuditEntry::<TestHasher>::genesis(record("create", 1_000, 10));
    let b = AuditEntry::link(&g, record("update", 2_000, 20)).expect("link b");
    let c = AuditEntry::link(&b, record("delete", 3_000, 30)).expect("link c");
    [g, b, c]
}

// GDPR Art. 30: the genesis entry's prev_hash is the zero value, anchoring the
// chain.
#[test]
fn genesis_prev_hash_is_zero() {
    let g = AuditEntry::<TestHasher>::genesis(record("create", 1_000, 10));
    assert_eq!(g.sequence, 0);
    assert_eq!(g.prev_hash, [0u8; 32]);
}

// DORA Art. 32: the canonical encoding is deterministic — equal records encode
// to identical bytes and hash identically on every call.
#[test]
fn encoding_and_hash_are_deterministic() {
    let a = AuditEntry::<TestHasher>::genesis(record("create", 1_000, 10));
    let b = AuditEntry::<TestHasher>::genesis(record("create", 1_000, 10));
    assert_eq!(a.canonical_bytes(), b.canonical_bytes());
    assert_eq!(a.entry_hash(), b.entry_hash());
    // Re-serialising the same entry twice is stable (GDPR Art. 9 retrievability).
    assert_eq!(a.canonical_bytes(), a.canonical_bytes());
}

// A different action produces a different encoding and hash (the chain can
// distinguish entries).
#[test]
fn distinct_records_hash_differently() {
    let a = AuditEntry::<TestHasher>::genesis(record("create", 1_000, 10));
    let b = AuditEntry::<TestHasher>::genesis(record("delete", 1_000, 10));
    assert_ne!(a.canonical_bytes(), b.canonical_bytes());
    assert_ne!(a.entry_hash(), b.entry_hash());
}

// DORA Art. 32 / NIS2 Art. 21: a well-formed chain links and verifies.
#[test]
fn chain_links_and_verifies() {
    let entries = chain();
    assert_eq!(entries[1].prev_hash, entries[0].entry_hash());
    assert_eq!(entries[2].prev_hash, entries[1].entry_hash());
    assert_eq!(verify_chain(&entries), Ok(()));
}

// DORA Art. 32: tampering with a recorded entry breaks the hash link, and
// verification reports exactly where.
#[test]
fn tamper_breaks_chain() {
    let mut entries = chain();
    // Mutate the middle entry's recorded action after it was linked.
    entries[1].record.action = "escalate-privileges".into();
    match verify_chain(&entries) {
        Err(ChainError::BrokenLink { sequence }) => assert_eq!(sequence, 2),
        other => panic!("expected BrokenLink at 2, got {other:?}"),
    }
}

// The genesis anchor is enforced: a chain that does not start at a zero-hash
// sequence-0 entry is rejected.
#[test]
fn missing_genesis_is_rejected() {
    let g = AuditEntry::<TestHasher>::genesis(record("create", 1_000, 10));
    let mut b = AuditEntry::link(&g, record("update", 2_000, 20)).expect("link");
    b.sequence = 0; // pretend the second entry is the start
    assert_eq!(verify_chain(&[b]), Err(ChainError::MissingGenesis));
}

// Reordering / gaps in sequence numbers are detected.
#[test]
fn non_contiguous_sequence_is_rejected() {
    let mut entries = chain();
    entries[2].sequence = 5;
    match verify_chain(&entries) {
        Err(ChainError::NonContiguousSequence { expected, found }) => {
            assert_eq!(expected, 2);
            assert_eq!(found, 5);
        }
        other => panic!("expected NonContiguousSequence, got {other:?}"),
    }
}

// A monotonic reading going backwards is flagged as a clock anomaly.
#[test]
fn monotonic_regression_is_detected() {
    let g = AuditEntry::<TestHasher>::genesis(record("create", 1_000, 100));
    let b = AuditEntry::link(&g, record("update", 2_000, 50)).expect("link");
    match verify_chain(&[g, b]) {
        Err(ChainError::MonotonicRegression { sequence }) => assert_eq!(sequence, 1),
        other => panic!("expected MonotonicRegression at 1, got {other:?}"),
    }
}

// NIS2 Art. 21: an entry carries its attribution — who and which request — so
// the trail is auditable, not anonymous.
#[test]
fn entry_carries_attribution() {
    let g = AuditEntry::<TestHasher>::genesis(record("create", 1_000, 10));
    assert_eq!(
        g.record.origin.principal().map(PrincipalId::as_str),
        Some("user:alice")
    );
    assert_eq!(
        g.record.correlation_id,
        CorrelationId::from_bytes([7u8; 16])
    );
    assert!(!g.record.correlation_id.is_nil());
}

// MiFID II RTS 25 (cross-cutting, the headline M1 capability): the divergence
// predicate runs over a *real chain*. Because every entry embeds a
// `TrustedInstant`, a compliance check is "every entry is Synced within the
// bound" — applied across the linked, verifiable chain, not a loose reading.
#[test]
fn rts25_divergence_predicate_over_a_chain() {
    let bound = core::time::Duration::from_micros(100);

    // A chain whose every entry is disciplined within 50 µs and links cleanly.
    let entries = chain();
    assert_eq!(verify_chain(&entries), Ok(()));
    assert!(
        entries
            .iter()
            .all(|entry| entry.record.time.traceable_within(bound)),
        "every entry should be traceable within the RTS 25 bound"
    );

    // Now a chain that is structurally sound but contains an entry whose clock
    // is Unverified: integrity still holds, yet the divergence predicate fails
    // — exactly the distinction RTS 25 evidence must surface.
    let genesis = AuditEntry::<TestHasher>::genesis(record("create", 1_000, 10));
    let mut undisciplined = record("update", 2_000, 20);
    undisciplined.time.traceability = Traceability::Unverified;
    let second = AuditEntry::link(&genesis, undisciplined).expect("link");
    let mixed = [genesis, second];

    assert_eq!(
        verify_chain(&mixed),
        Ok(()),
        "chain integrity is independent of clock trust"
    );
    assert!(
        !mixed
            .iter()
            .all(|entry| entry.record.time.traceable_within(bound)),
        "the predicate must fail when any entry is not traceable within the bound"
    );
}

// An empty slice is a valid empty chain (no entries, nothing to break).
#[test]
fn empty_chain_verifies() {
    let entries: [AuditEntry<TestHasher>; 0] = [];
    assert_eq!(verify_chain(&entries), Ok(()));
}
