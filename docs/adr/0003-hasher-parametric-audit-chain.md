# ADR 0003 — Hasher-parametric audit chain

- Status: accepted
- Date: 2026-06-08

## Context

The audit chain hardcoded BLAKE3: each `AuditEntry.prev_hash` was the BLAKE3
hash of the previous entry's canonical serialisation. BLAKE3 is an excellent
default for a hosted service, but the chain logic — canonical encoding, linking,
verification — is hash-agnostic, and the EOS kernel needs the same chain under
SHA-256 (its measured-boot and attestation story standardises on SHA-256, and
pulling BLAKE3 into ring 0 is undesirable). Hardcoding the primitive forces a
fork of the chain logic to change the hash.

## Decision

Make the chain logic generic over a `Hasher` port defined in the spine:

```rust
pub trait Hasher {
    type Output: AsRef<[u8]> + Clone + Eq;
    fn hash(input: &[u8]) -> Self::Output;
}
```

The `AuditEntry` chain logic and `verify_chain` in `themelio-foundation::audit`
are written against `H: Hasher`. The concrete primitive is chosen by the
consumer:

- Hosted runtime: BLAKE3 (`themelio-audit` default).
- EOS kernel: SHA-256, via its own `Hasher` impl.

Both share the chain *logic*; neither forks it. The canonical encoding remains
deterministic (`BTreeMap` fields, stable order) so a chain verifies identically
regardless of which hasher produced it, given the same hasher on both ends.

## Consequences

- The audit-integrity matrix rows reference the `Hasher` port, not BLAKE3
  (see `docs/compliance.md`, DORA Art. 32 / ISO A.8.15 rows, layer
  `spine + runtime`).
- A consumer must not mix hashers within one chain; the chain is parameterised
  by a single `H` for its lifetime.
- BLAKE3 stays the documented hosted default so existing guidance and the
  `FileAuditLogger` API are unchanged for hosted users.
- Refined by ADR 0004: `Hasher::Output` gains a `Default` bound so the
  zero-genesis `prev_hash` is expressible hasher-agnostically (the 32-byte
  BLAKE3/SHA-256 outputs both satisfy it). The concrete `AuditEntry` field set
  and canonical byte layout this trait hashes are specified there.
