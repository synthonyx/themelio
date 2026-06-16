# ADR 0009 — Backend erasure & tombstone attribution

- Status: accepted
- Date: 2026-06-09

## Context

ADR 0008 put the GDPR erasure *trait surface* (`Erasable`, `DataSubjectId`) in
the spine and deferred the runtime-tier **backend** side. A regulated store has
to distinguish two things the base byte-CRUDP `Backend` (ADR 0005) cannot
express: a **soft delete** that removes personal data from the active view but
*records that a deletion happened and who did it* (GDPR Art. 5(1)(e) storage
limitation + Art. 30 records of processing), and a **hard erasure** that removes
the data and every trace of it for a subject's right to be forgotten (Art. 17).
The base `Backend` is deliberately byte-opaque and compliance-free; we do not
want to couple it to spine compliance types.

## Decision

Add a separate trait `ErasableBackend: Backend` in `themelio-storage`; the base
`Backend` is unchanged and keeps no compliance dependency. The compliance trait
depends on `themelio-foundation` for `OriginSnapshot` (runtime → spine, inward).

```rust
pub struct Tombstone { pub origin: OriginSnapshot }

pub trait ErasableBackend: Backend {
    fn soft_delete(&self, key: &[u8], origin: OriginSnapshot)
        -> impl Future<Output = Result<(), Self::Error>> + Send;
    fn purge(&self, keys: &[&[u8]])
        -> impl Future<Output = Result<(), Self::Error>> + Send;
    fn tombstone(&self, key: &[u8])
        -> impl Future<Output = Result<Option<Tombstone>, Self::Error>> + Send;
}
```

- **Two delete tiers.** `soft_delete` replaces a key's value with a
  `Tombstone { origin }`: the personal data is gone from the active view
  (`read`/`paginate` skip tombstoned keys), but the *fact* of deletion and *who*
  did it is retained and inspectable via `tombstone(key)`. `purge` hard-removes a
  key set **and** its tombstones — no trace — for Art. 17.
- **The backend stays byte-opaque about subjects.** `purge` takes a key set, not
  a `DataSubjectId`. The `DataSubjectId → keys` index is the product's
  (consuming-themelio.md: the spine gives `Erasable` + `DataSubjectId`, the
  product wires the cascade). A backend-native `erase_subject` (indexed delete by
  subject) is the Postgres story, deferred to M5.
- **No deletion time in the tombstone.** The *when / who / evidence* of a delete
  is the audit chain's job (the module records an `AuditEntry` via `cx.record`
  when it deletes); the tombstone records only `origin`. This keeps the backend
  free of a Clock.
- **Retention-by-age is deferred.** `RetentionPolicy` / `apply_retention`
  (sweeping by entry age) needs the backend to track write-time (a Clock in the
  storage tier) — a larger decision, its own increment. Those matrix rows stay
  `PLANNED`.

## Consequences

- The base `Backend` contract (and the M3 `MemoryBackend`'s observable CRUDP
  behaviour) is unchanged; compliance capability is opt-in via `ErasableBackend`.
- `MemoryBackend` stores `BTreeMap<Vec<u8>, Entry>` (`Live | Tombstoned`); base
  reads/lists see only `Live`. `themelio-storage-memory` gains a
  `themelio-foundation` dependency (for `OriginSnapshot`) and a `proptest`
  dev-dependency.
- `ErasableBackend` is unsealed (a future Postgres backend implements it too);
  adding a method later is a minor-version-breaking change, so growth prefers
  defaulted methods.
- Art. 17 (purge), Art. 30 (origin in tombstones), and the soft-delete half of
  Art. 5(1)(e) go live; the retention-by-age rows and all Postgres rows stay
  `PLANNED`.
