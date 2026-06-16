# Themelio developer guide

For developers *using* Themelio to build services. The guide teaches the mental
model and the idioms; the rustdoc API reference (`cargo doc`) covers per-item
detail. Building a specific Synthonyx product instead? See
[`../consuming-themelio.md`](../consuming-themelio.md).

The guide grows with the library — a chapter is written when the capability it
teaches lands (tracked per milestone in [`../roadmap.md`](../roadmap.md)), so it
never teaches something that does not exist yet.

These chapters teach the library itself. Worked, **copyable** starting points
for a *specific standard* — a whole compliant flow you copy-and-amend rather than
read — live separately in [`../../boilerplates/`](../../boilerplates/).

## Chapters

| Chapter | Teaches | Status |
|---|---|---|
| [Philosophy](philosophy.md) | compliance-by-construction; spine vs runtime; primitives that profile over frameworks; the licensing stance | **written** |
| [Trusted time](trusted-time.md) | choosing a `Clock`, reading divergence bounds, asserting them over the chain | **written** |
| [Exact decimal arithmetic](exact-decimal.md) | `Decimal<const SCALE: u32>` — base-ten-exact fixed-point for amounts, thresholds, rates; type-level scale (mismatch is a compile error); explicit `RoundingMode` on lossy ops; why not float; and `Money<SCALE>` (currency-tagged `Decimal` + ISO-4217 `Currency`) — currencies can't be silently mixed, splits conserve money (largest-remainder allocation), working precision ≥ minor units, amounts-vs-prices | **written** |
| [The audit chain](audit-chain.md) | the `Hasher`-parametric chain, what an `AuditEntry` records, verifying it | **written** |
| [Trace context](trace-context.md) | trace ids (`CorrelationId`) + span ids (`SpanId`) as spine values with a lowercase-hex form; how the trace id already flows through the audit chain as DORA attribution evidence; the W3C `traceparent` format + `TraceContext` + the total, never-panic parser; executor-agnostic with an opt-in tokio task-local; the HTTP-header binding is the adapter's (M5) job | **written** |
| [Building a consumer](building-a-consumer.md) | depending on the facade, ingesting evidence, defining a product `Control`, asserting the divergence predicate — and why policy lives in the consumer, not the spine | **written** |
| [Composing a service](composing-a-service.md) | declaring a `Config`, implementing `Module` + `Hooks` + `DispatchAsync` per operation, wiring with `RuntimeBuilder`, calling operations, reading time + recording audit through `Context`, holding a `Backend` — executor-agnostic, with the module self-attributing | **written** |
| [The compliance vocabulary](compliance-vocabulary.md) | tagging personal data with `Pii<T, C>`, wrapping credentials in `Secret<T>` (the `Zeroize` port, best-effort vs hardened), the classification taxonomy + `Erasable`, GDPR backend erasure (`ErasableBackend`: soft-delete vs purge, tombstone attribution, wiring Art. 17 in a consumer), retention-by-age (`RetentionPolicy` + `RetentionBackend`: a clock-injected `MemoryBackend`, Art. 5(1)(e) as an `on_idle` sweep), reporting deadlines (`ReportingDeadline` — `RetentionPolicy`'s sibling, DORA Art. 19's 24h window via reuse of `Severity::Critical` + the audit chain, no incident crate), and the optional `serde` feature | **written** |
| [Hashing passwords](passwords.md) | the authentication knowledge factor: `Argon2Password::new()`/`hash`/`verify`, plaintext as a `Secret<Vec<u8>>` (zeroized, never serialised), the PHC string you store, typed `PasswordError` (a wrong password is an `Err`, not a panic or a bool), and why it is a concrete type rather than a port. MFA + the auth-flow are later. | **written** |
| [A second factor](mfa.md) | the authentication possession factor: the `MfaMechanism` trait + the concrete `EmailCodeMechanism` (pins BLAKE3, like `FileAuditLogger`), the `issue` (deliver the `Secret<Vec<u8>>` code, persist the challenge) → `verify` (constant-time) flow, storing only `H(code‖salt)` with a fresh per-challenge salt, the fast-hash-for-ephemeral-codes rationale (vs. a slow hash for passwords), and typed `MfaError`. Pairs with the passwords chapter (knowledge + possession → SCA); delivery, TTL, and the combined auth flow are `themelio-runtime`'s `auth` module, covered next. | **written** |
| [Logging a user in](auth.md) | the PSD2 SCA login flow — the capstone of the passwords + MFA chapters: `Auth<M: MfaMechanism>` composing the knowledge + possession factors; the library-mediated, stateless two-call flow (`login_initiate` → deliver the code + persist the `LoginPending`; `login_complete` → verify within the TTL deadline); the constant-time unknown-subject Argon2 warmup that keeps `Rejected` (wrong password) indistinguishable from an unknown email (anti-enumeration, Art. 6); that `Auth` takes `now` + returns `AuditRecord`s the caller logs and the caller supplies credentials (product policy); and the typed `AuthError` (a rejected login is an outcome, not an error) | **written** |
| [Persistence](persistence.md) | moving a module to a real (durable) backend: `PostgresBackend<C: Clock>` over a caller-provided `PgPool` + `Clock`, `ensure_schema`, and the *same* `Backend`/`ErasableBackend`/`RetentionBackend` traits as the in-memory backend (so a service swaps backends without touching the module); the no-TLS-in-the-kit note (TLS is the application's feature); backend-native erase-by-subject + encryption-at-rest are M5.2. ADR 0015 | **written** |
| [Wiring an adapter](wiring-an-adapter.md) | exposing a runtime over HTTP via `themelio-apis`' `axum` feature: the `Api` builder, ops-as-routes (with the per-route serde opt-in), the pluggable origin extractor + `anonymous_origin`, the inbound `traceparent` edge unifying W3C trace with audit correlation, the `DispatchError` → HTTP status table, serving the produced `axum::Router` on the consumer's own tokio (no TLS in the kit), and why this one adapter may own `axum` while no other crate may | **written** |
| Testing your compliance | writing the proving test, profiling a framework over primitives | with M4 |

## The shortest possible start

Add the facade and enable the features you need; or depend on member crates
directly for a tighter dependency tree:

```toml
[dependencies]
themelio = { version = "0.1", features = ["compliance"] }
```

The spine is always available. Runtime-tier features appear as their crates
land. Read [Philosophy](philosophy.md) first — the idioms make sense once the
*why* is in place.
