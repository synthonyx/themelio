//! Audit chain (ADR 0003 — hasher-parametric; ADR 0004 — entry shape and
//! canonical encoding).
//!
//! An audit entry freezes one audited action — *when* (a [`TrustedInstant`]
//! carrying its own [`Traceability`]), *who* (an
//! [`OriginSnapshot`]), *which request* (a [`CorrelationId`]), and *what* (an
//! opaque action label) — and links to the previous entry by hash. The chain
//! is generic over the [`Hasher`] port, so one chain is one hasher *by
//! construction*: a heterogeneous-hasher chain does not type-check.
//!
//! The spine carries the entry types, the canonical encoding, the chain-linking
//! logic, and [`verify_chain`]. Concrete sinks (`FileAuditLogger`, BLAKE3) and
//! the BLAKE3/SHA-256 [`Hasher`] impls live in the runtime tier / with the
//! consumer.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

use crate::correlation::CorrelationId;
use crate::origin::OriginSnapshot;
use crate::time::{SyncSource, Traceability, TrustedInstant};

/// The hashing port the audit chain is parameterised over (ADR 0003).
///
/// A marker type implements this to supply a concrete primitive: BLAKE3 for a
/// hosted service, SHA-256 for the EOS kernel. The `Default` bound lets the
/// genesis entry express a zero `prev_hash` hasher-agnostically (ADR 0004).
pub trait Hasher {
    /// The hash output (e.g. `[u8; 32]`). `Default` is the zero-genesis value.
    type Output: AsRef<[u8]> + Clone + Eq + Default;

    /// Hash `input`. Deterministic: equal input yields equal output.
    fn hash(input: &[u8]) -> Self::Output;
}

/// The content of one audited action, independent of its place in the chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    /// When the action occurred, with its traceability to UTC.
    pub time: TrustedInstant,
    /// Who the action is attributed to.
    pub origin: OriginSnapshot,
    /// The logical request the action belongs to ([`CorrelationId::NIL`] = none).
    pub correlation_id: CorrelationId,
    /// An opaque, product-defined label for what happened. The spine never
    /// parses it.
    pub action: String,
}

impl AuditRecord {
    /// Assemble a record. `action` is an opaque label.
    #[must_use]
    pub fn new(
        time: TrustedInstant,
        origin: OriginSnapshot,
        correlation_id: CorrelationId,
        action: impl Into<String>,
    ) -> Self {
        Self {
            time,
            origin,
            correlation_id,
            action: action.into(),
        }
    }
}

/// A record placed in the hash chain: its content, its 0-based position, and
/// the hash of the previous entry. Generic over the hasher (ADR 0003/0004), so
/// a chain cannot mix hashers. Construct only via [`AuditEntry::genesis`] and
/// [`AuditEntry::link`] — there is no way to set `prev_hash`/`sequence` by hand.
pub struct AuditEntry<H: Hasher> {
    /// 0-based position in the chain.
    pub sequence: u64,
    /// The audited content.
    pub record: AuditRecord,
    /// Hash of the previous entry; the [`Hasher::Output`] default (zero) for
    /// the genesis.
    pub prev_hash: H::Output,
}

impl<H: Hasher> AuditEntry<H> {
    /// The first entry of a chain: sequence 0, `prev_hash` the zero value.
    #[must_use]
    pub fn genesis(record: AuditRecord) -> Self {
        Self {
            sequence: 0,
            record,
            prev_hash: H::Output::default(),
        }
    }

    /// Append `record` after `prev`: sequence `prev + 1`, `prev_hash` the hash
    /// of `prev`. Errors (rather than wraps) if the chain would exceed
    /// `u64::MAX` entries.
    ///
    /// # Errors
    /// [`ChainError::SequenceOverflow`] if `prev.sequence` is `u64::MAX`.
    pub fn link(prev: &Self, record: AuditRecord) -> Result<Self, ChainError> {
        let sequence = prev
            .sequence
            .checked_add(1)
            .ok_or(ChainError::SequenceOverflow)?;
        Ok(Self {
            sequence,
            record,
            prev_hash: prev.entry_hash(),
        })
    }

    /// This entry's hash — what the next entry stores as its `prev_hash`.
    #[must_use]
    pub fn entry_hash(&self) -> H::Output {
        H::hash(&self.canonical_bytes())
    }

    /// The deterministic byte encoding that is hashed (ADR 0004). Fields are
    /// collected into a `BTreeMap` (sorted-key iteration → stable order) and
    /// emitted as `len(key) ‖ key ‖ len(value) ‖ value` with `u64` little-
    /// endian length prefixes.
    #[must_use]
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut fields: BTreeMap<&'static str, Vec<u8>> = BTreeMap::new();
        fields.insert("sequence", self.sequence.to_le_bytes().to_vec());
        fields.insert(
            "wall_clock",
            self.record
                .time
                .wall_clock
                .as_nanos()
                .to_le_bytes()
                .to_vec(),
        );
        fields.insert(
            "monotonic",
            self.record.time.monotonic.as_nanos().to_le_bytes().to_vec(),
        );
        fields.insert(
            "traceability",
            encode_traceability(self.record.time.traceability),
        );
        fields.insert("origin", encode_origin(&self.record.origin));
        fields.insert(
            "correlation_id",
            self.record.correlation_id.to_bytes().to_vec(),
        );
        fields.insert("action", self.record.action.as_bytes().to_vec());
        fields.insert("prev_hash", self.prev_hash.as_ref().to_vec());

        let mut out = Vec::new();
        for (key, value) in &fields {
            out.extend_from_slice(&len_prefix(key.len()));
            out.extend_from_slice(key.as_bytes());
            out.extend_from_slice(&len_prefix(value.len()));
            out.extend_from_slice(value);
        }
        out
    }
}

// usize → u64 is lossless on every supported target (≤ 64-bit pointers); a
// field longer than `u64::MAX` bytes cannot exist in memory. Fixed width keeps
// the encoding identical across 32- and 64-bit platforms.
#[allow(clippy::cast_possible_truncation)]
fn len_prefix(len: usize) -> [u8; 8] {
    (len as u64).to_le_bytes()
}

fn source_tag(source: SyncSource) -> u8 {
    match source {
        SyncSource::Ntp => 0,
        SyncSource::Ptp => 1,
        SyncSource::Gnss => 2,
        SyncSource::Hardware => 3,
        SyncSource::Authority => 4,
    }
}

fn encode_traceability(traceability: Traceability) -> Vec<u8> {
    match traceability {
        Traceability::Unverified => alloc::vec![0u8],
        Traceability::Synced {
            source,
            max_divergence,
        } => {
            let mut out = Vec::new();
            out.push(1u8);
            out.push(source_tag(source));
            out.extend_from_slice(&max_divergence.as_nanos().to_le_bytes());
            out
        }
    }
}

fn encode_origin(origin: &OriginSnapshot) -> Vec<u8> {
    match origin {
        OriginSnapshot::System => alloc::vec![0u8],
        OriginSnapshot::Principal(principal) => {
            let mut out = Vec::new();
            out.push(1u8);
            out.extend_from_slice(principal.as_str().as_bytes());
            out
        }
    }
}

/// Why a chain failed verification. A spine error: implements
/// [`core::error::Error`], never panics.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChainError {
    /// A chain longer than `u64::MAX` entries was attempted.
    SequenceOverflow,
    /// The first entry is not a genesis (sequence 0 with a zero `prev_hash`).
    MissingGenesis,
    /// An entry's `prev_hash` does not match the previous entry's hash —
    /// the chain has been tampered with or reordered.
    BrokenLink {
        /// The sequence number of the entry whose link is broken.
        sequence: u64,
    },
    /// Sequence numbers are not contiguous from 0.
    NonContiguousSequence {
        /// The sequence number expected at this position.
        expected: u64,
        /// The sequence number actually found.
        found: u64,
    },
    /// A monotonic reading went backwards relative to the previous entry —
    /// an intra-chain clock anomaly.
    MonotonicRegression {
        /// The sequence number of the offending entry.
        sequence: u64,
    },
}

impl fmt::Display for ChainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChainError::SequenceOverflow => f.write_str("audit chain exceeds u64::MAX entries"),
            ChainError::MissingGenesis => {
                f.write_str("first audit entry is not a genesis (sequence 0, zero prev_hash)")
            }
            ChainError::BrokenLink { sequence } => {
                write!(f, "broken hash link at audit entry {sequence}")
            }
            ChainError::NonContiguousSequence { expected, found } => {
                write!(
                    f,
                    "non-contiguous audit sequence: expected {expected}, found {found}"
                )
            }
            ChainError::MonotonicRegression { sequence } => {
                write!(f, "monotonic clock regression at audit entry {sequence}")
            }
        }
    }
}

impl core::error::Error for ChainError {}

/// Verify a chain end to end: the first entry is a genesis, sequence numbers
/// are contiguous from 0, every `prev_hash` matches the prior entry's hash, and
/// monotonic readings never go backwards. An empty slice is a valid (empty)
/// chain.
///
/// # Errors
/// The first [`ChainError`] encountered (see its variants).
pub fn verify_chain<H: Hasher>(entries: &[AuditEntry<H>]) -> Result<(), ChainError> {
    let Some((first, rest)) = entries.split_first() else {
        return Ok(());
    };
    if first.sequence != 0 || first.prev_hash != H::Output::default() {
        return Err(ChainError::MissingGenesis);
    }

    let mut prev = first;
    let mut expected = 1u64;
    for entry in rest {
        if entry.sequence != expected {
            return Err(ChainError::NonContiguousSequence {
                expected,
                found: entry.sequence,
            });
        }
        if entry.prev_hash != prev.entry_hash() {
            return Err(ChainError::BrokenLink {
                sequence: entry.sequence,
            });
        }
        if entry.record.time.monotonic < prev.record.time.monotonic {
            return Err(ChainError::MonotonicRegression {
                sequence: entry.sequence,
            });
        }
        expected = expected
            .checked_add(1)
            .ok_or(ChainError::SequenceOverflow)?;
        prev = entry;
    }
    Ok(())
}

/// The port a runtime audit sink implements. The spine defines the contract;
/// the concrete sink (`FileAuditLogger`, BLAKE3-backed) lives in the runtime
/// tier. The logger is responsible for linkage and durability; it returns the
/// entry it appended.
pub trait AuditLogger {
    /// The hasher the sink chains with.
    type Hasher: Hasher;
    /// The sink's failure type. `Send + Sync + 'static` so it composes across
    /// the async/thread boundaries a hosted logger crosses and can be boxed
    /// into a `DispatchError` later without a breaking bound change.
    type Error: core::error::Error + Send + Sync + 'static;

    /// Append `record` to the chain, returning the linked entry.
    ///
    /// # Errors
    /// The sink's [`AuditLogger::Error`] if linkage or persistence fails.
    fn append(&mut self, record: AuditRecord) -> Result<AuditEntry<Self::Hasher>, Self::Error>;
}

// Manual trait impls: deriving would impose a spurious `H: Clone/Debug/…` bound,
// but `AuditEntry` stores only `H::Output`, which already carries the needed
// bounds via the `Hasher` trait.
impl<H: Hasher> Clone for AuditEntry<H> {
    fn clone(&self) -> Self {
        Self {
            sequence: self.sequence,
            record: self.record.clone(),
            prev_hash: self.prev_hash.clone(),
        }
    }
}

impl<H: Hasher> PartialEq for AuditEntry<H> {
    fn eq(&self, other: &Self) -> bool {
        self.sequence == other.sequence
            && self.record == other.record
            && self.prev_hash == other.prev_hash
    }
}

impl<H: Hasher> Eq for AuditEntry<H> {}

impl<H: Hasher> fmt::Debug for AuditEntry<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuditEntry")
            .field("sequence", &self.sequence)
            .field("record", &self.record)
            .field("prev_hash", &self.prev_hash.as_ref())
            .finish()
    }
}
