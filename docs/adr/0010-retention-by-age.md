# ADR 0010 — Retention-by-age via a clock-injected backend

- Status: accepted
- Date: 2026-06-09

## Context

ADR 0009 landed GDPR erasure (soft-delete + purge) but deferred **retention by
age** (Art. 5(1)(e): personal data kept no longer than necessary), because
sweeping entries "older than X" requires the backend to know each entry's
write-time — and the byte-CRUDP `Backend` is deliberately Clock-free. This
increment adds retention, deciding how time enters the storage tier.

## Decision

**Time enters the backend through an injected `Clock` (ADR 0002 port); the base
`Backend` trait is unchanged.**

- **`RetentionPolicy` (spine, `themelio-compliance`)** — a mechanism-neutral
  policy value: `RetentionPolicy { max_age: Duration }` plus
  `is_expired(now: TrustedInstant, written: TrustedInstant) -> bool` (safe-math
  age comparison; clock-skew/overflow → not expired). The *duration* a product
  chooses is its policy; the spine carries the value + the predicate.
- **`RetentionBackend: Backend` (runtime, `themelio-storage`)** —
  `apply_retention(now, policy) -> Result<usize, Error>` sweeps expired entries,
  returning how many were swept. `themelio-storage` gains a `themelio-compliance`
  dependency for `RetentionPolicy` (runtime → spine, inward).
- **`MemoryBackend<C: Clock = NoClock>`** — the backend is now generic over its
  clock, stamping a `TrustedInstant` on each write. `MemoryBackend::new()`
  remains no-arg and yields `MemoryBackend<NoClock>` (existing call sites and the
  demo are **unchanged**); `MemoryBackend::with_clock(clock)` injects a real
  clock for retention. `apply_retention` tombstones expired live entries
  (attributed to `OriginSnapshot::System` — an automated sweep, composing with
  ADR 0009's tombstones; the data goes, the deletion record stays).
- **`NoClock` is a safe default.** It implements `Clock` returning a *far-future*
  instant, so under the default clock every entry's age is negative and
  `apply_retention` is a no-op — a non-retention backend cannot accidentally
  expire its data.

## Consequences

- `MemoryBackend::new()` is unchanged (→ `MemoryBackend<NoClock>`); no existing
  call site (the demo, the inc-2 tests) changes. Retention is opt-in via
  `with_clock`.
- Retention reuses the tombstone mechanism — an expired entry becomes a
  `System`-attributed tombstone (the value is gone; the record that retention
  removed it stays for audit). Purge-on-expiry (vs tombstone) can be a future
  policy refinement.
- `themelio-storage` now depends on `themelio-compliance` (for `RetentionPolicy`)
  in addition to `themelio-foundation`; both are inward (spine) deps. The base
  `Backend` trait stays byte-pure.
- The Postgres durable retention sweep (`PostgresBackend::apply_retention`) is
  M5 and stays `PLANNED`.
