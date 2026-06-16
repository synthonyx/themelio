# ADR 0016 — Backend subject-erasure & encryption-at-rest

- Status: accepted
- Date: 2026-06-09

## Context

M5.1 (ADR 0015) shipped the byte-opaque `PostgresBackend`. Two GDPR rows remain:
Art. 17 backend-native erasure by subject, and Art. 32 encryption-at-rest for
sensitive personal data. Both need data the base `Backend` trait deliberately
does not carry — `create(key, value)` conveys neither a subject nor a
sensitivity — so this records how each is satisfied without breaking the
byte-opaque contract or the spine.

## Decision

- **`erase_subject` is a Postgres-native optimization, built in-place.** The
  product already owns the `DataSubjectId → keys` index (ADR 0008/0009,
  consuming-themelio.md) and erases via `purge(keys)`. Postgres can instead store
  a nullable `subject_id TEXT` column and do one indexed `DELETE`. There is
  **one consumer** (the durable backend), so per rule-of-three this is *inherent*
  methods on `PostgresBackend`, not a promoted trait and not a `Backend` change:
  - `create_for_subject(key, value, &DataSubjectId)` — a write that opts into
    subject-indexing (plain `create` leaves `subject_id` NULL).
  - `erase_subject(&DataSubjectId) -> usize` — `DELETE … WHERE subject_id = $1`,
    returning the count. `MemoryBackend` keeps its purge-fan-out story unchanged.
    If a second backend needs it, promote to a trait then.
- **Encryption is encrypt-all-when-keyed.** The `Pii<_, Sensitive>` marker is
  lost at the byte boundary (serde is transparent; the backend sees only
  `Vec<u8>`), so the backend *cannot* selectively encrypt by sensitivity without
  a parallel column that re-introduces the metadata-carrying coupling. Instead:
  if the backend is constructed with a key, **every value column is AEAD-encrypted
  at rest**; keys stay plaintext so lookup/paginate/`erase_subject` still work.
  This is mechanism-neutral, defense-in-depth, and a *superset* of the
  requirement (sensitive data is encrypted at rest). Sensitivity classification
  stays a type-level concern in the product (`Pii<_, Sensitive>`).
- **Cipher: XChaCha20Poly1305** (RustCrypto, MIT/Apache — `cargo deny`-clean, no
  `ring`/OpenSSL). Its 24-byte nonce is large enough that a **random** nonce per
  write (no per-key message-count ceiling) is safe — generated via `getrandom`,
  matching the kit's established concrete-RNG pattern (`themelio-mfa`); there is
  no RNG port yet and adding one is deferred foundation work. The stored value is
  `nonce ‖ ciphertext+tag`. The key is injected as the spine `Secret<[u8; 32]>`
  via a `with_encryption` builder; a `KeyProvider`/KMS port is a clean future
  addition (rule-of-three: one consumer now → an injected key).
- **Matrix:** reword row 87 — its "`Backend::write` carries sensitivity" sketch
  never held (the marker is gone by the byte boundary) — to "AEAD value-column
  encryption-at-rest, opt-in via an injected key". Flip rows 80 + 87 live.

## Consequences

- `themelio-storage-postgres` gains `chacha20poly1305` + `getrandom` (confined to
  this backend crate; spine and the base `Backend` trait untouched). New public
  surface: `create_for_subject`, `erase_subject`, `with_encryption`,
  `PostgresError::Crypto`. `XChaCha20Poly1305` stays internal (not in any
  signature). Add to `docs/adr/README.md`. No review-register entry — the GDPR
  Art. 17/32 mappings are confident, not `[assumed]`.
- After this increment one PLANNED matrix row remains (DORA Art. 19 incident, M5.3).
