# ADR 0004 — AuditEntry shape and canonical encoding

- Status: accepted
- Date: 2026-06-08

## Context

ADR 0003 made the audit chain generic over a `Hasher` port and stated the
chain's canonical encoding "remains deterministic (BTreeMap fields, stable
order) so a chain verifies identically regardless of which hasher produced it".
It deliberately left two things unspecified: the *concrete field set* of an
`AuditEntry`, and the *exact byte layout* that gets hashed. M1 has to pin both
down, because the moment a real chain is written to disk by `FileAuditLogger`
(M1, runtime tier) the layout is a compatibility surface — changing it later
silently invalidates every previously written chain. The shape also decides
what the chain can *attest to*: a chain with no attribution cannot satisfy the
MiFID/ECSPR record-keeping rows, so the attribution fields must be designed in
now even though those rows are not the M1 deliverable.

## Decision

**Field set.** An entry separates the *recorded content* from the *chain
linkage*:

```rust
/// The content of one audited action (chain-independent).
pub struct AuditRecord {
    pub time: TrustedInstant,        // when — carries its own Traceability (ADR 0002)
    pub origin: OriginSnapshot,      // who — frozen, concrete attribution
    pub correlation_id: CorrelationId, // which logical request (NIL = none)
    pub action: String,              // what — an opaque, product-defined label
}

/// A record placed in the chain. Generic over the hasher, so one chain is one
/// hasher by construction (ADR 0003's "must not mix hashers" becomes a type law).
pub struct AuditEntry<H: Hasher> {
    pub sequence: u64,               // 0-based position; +1 per link (checked)
    pub record: AuditRecord,
    pub prev_hash: H::Output,        // link to the previous entry
}
```

**Linking helpers build a well-formed chain.** `AuditEntry::genesis(record)`
builds sequence 0 with `prev_hash = H::Output::default()` (all-zero for the
32-byte outputs in use) — this is the "first-entry hash initialised to zero" the
matrix references. `AuditEntry::link(prev, record)` sets `sequence =
prev.sequence.checked_add(1)` (a chain longer than `u64::MAX` is an error, not a
wrap) and `prev_hash = prev.entry_hash()`. These are the way to *grow* a chain.

**Integrity comes from verification, not field privacy.** The fields are public.
This is deliberate: a tamper is something done to bytes (on disk, over a wire),
which no constructor can prevent, so the security property is that
`verify_chain` *detects* any sequence/link/anomaly tampering — not that the type
makes a bad chain unconstructable. Public fields are what let the test suite
build deliberately-tampered chains to prove detection, and what let a runtime
persistence layer reconstruct entries when decoding a stored chain before
re-verifying it. The guarantee is "a tampered chain fails `verify_chain`", which
is the guarantee that survives serialisation.

**Canonical encoding.** `AuditEntry::canonical_bytes()` realises ADR 0003's
"BTreeMap fields, stable order" concretely: each field is encoded into a
`BTreeMap<&'static str, Vec<u8>>`, then serialised by iterating the map (keys
are sorted, so order is deterministic and independent of source field order)
emitting, per field, `len(key) ‖ key ‖ len(value) ‖ value` with `u64` little-
endian length prefixes. Length-framing every field removes concatenation
ambiguity. Sub-encodings are fixed:

- integers — little-endian (`u64`/`i128`/`u128` via `to_le_bytes`);
- `Traceability` — `[0]` for `Unverified`; `[1, source_tag, divergence_nanos:u128-le]` for `Synced`;
- `OriginSnapshot` — `[0]` for `System`; `[1] ‖ principal_utf8` for `Principal`;
- `CorrelationId` — its raw 16 bytes; `action` — its UTF-8 bytes.

`entry_hash()` is `H::hash(&canonical_bytes())`; that value becomes the next
entry's `prev_hash`.

**Verification.** `verify_chain::<H>(&[AuditEntry<H>])` checks: entry 0 is a
genesis (`prev_hash == default`), each subsequent `prev_hash` equals the prior
`entry_hash()`, sequences are contiguous from 0, and (anomaly check) monotonic
readings are non-decreasing. It returns a typed `ChainError` (spine error,
`core::error::Error`), never panics.

**Port.** `AuditLogger` is the spine-defined trait a runtime sink implements;
it takes an `AuditRecord` and is responsible for linkage + durability. Its exact
signature lands with `FileAuditLogger` (M1, `themelio-audit`).

This refines ADR 0003 in one way: `Hasher::Output` gains a `Default` bound so
the zero-genesis sentinel is expressible hasher-agnostically. The 32-byte
BLAKE3/SHA-256 outputs both satisfy it; the refinement is noted on ADR 0003.

## Consequences

- The on-disk/over-the-wire chain layout is now a defined compatibility
  surface; changing any sub-encoding is a breaking change to written chains and
  must be treated as such (a format-version field is **not** added for v1 —
  noted as a future option rather than built speculatively).
- `action` is an opaque label: the spine never parses it, keeping policy out of
  the primitive. Structured action data, if needed, is the product's concern.
- Attribution (`origin`, `correlation_id`) is in the entry from M1, so the
  MiFID Art. 16(6) / ECSPR Art. 26 record-keeping rows can be satisfied later
  without reshaping the entry (and thus without breaking existing chains).
- `AuditEntry<H>` being generic means a heterogeneous-hasher chain does not
  typecheck — ADR 0003's "one hasher per chain" is enforced by the compiler,
  not a convention.
- No new `review-register.md` entry: this is a settled design, not an
  unconfirmed regulatory mapping. The format-version deferral is recorded here.
