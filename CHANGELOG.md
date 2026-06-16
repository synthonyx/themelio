# Changelog

All notable changes to this project are documented here. The format is loosely
[Keep a Changelog](https://keepachangelog.com/); this project adheres to plain
`x.y.z` versioning with no pre-release suffixes (see docs/release-process.md).

## [Unreleased]

### Changed — crate consolidation (ADR 0025)
- **14 crates consolidated into 5; version `0.6.1`.** The spine `themelio-compliance`
  and `themelio-primitives` are now feature-gated modules of **`themelio-foundation`**
  (`compliance` / `primitives` features; `themelio_foundation::compliance::*` /
  `::primitives::*`). The runtime crates `themelio-audit`, `-clock`, `-password`,
  `-mfa`, `-auth`, `-tracing` are now feature-gated modules of **`themelio-runtime`**.
  The storage trait + backends are **`themelio-storages`** (`memory` default,
  `postgres` feature); the HTTP adapter is **`themelio-apis`** (`axum` feature) —
  both plural *container* crates that grow by feature, not by new crate. The
  **facade `themelio`'s feature names are unchanged**, so consumer code is
  unaffected. Heavy dependencies (blake3, libc, argon2, subtle, getrandom, tokio,
  sqlx, chacha20poly1305, axum) are now opt-in: a default build pulls none of them.
  Supersedes ADR 0001's crate enumeration (the spine/runtime split stands). EOS's
  `themelio-foundation` dependency stays valid (compliance/primitives become
  features it enables).

### Versioning
- **Workspace version set to `0.6.0` for the first crates.io publish (ADR 0024).**
  This is a **hard, breaking discontinuity** from the pre-rebuild `0.6.x` crates of
  the same names: the rebuild is a greenfield two-tier library with an entirely new
  public API, **not** semver-continuous with the old line. Consumers of any
  pre-rebuild `themelio*` `0.6.x` must treat `0.6.0` as a fresh start and re-read
  the API. `0.x` remains pre-production (the API may still break on minor bumps);
  `1.0.0` is reserved for the production-ready, well-tested state. Publishing goes
  through the filtered GitHub mirror + OIDC flow (ADR 0024); before the first
  publish, confirm each crate name's `0.6.0` exceeds any version already on
  crates.io and bump to the next free version if not.

### Changed
- **M5.6 — review-register cleared (the 1.0 regulatory gate).** All five entries
  accepted by the domain owner (2026-06-09): RR-1 (MiFID II article mapping +
  divergence tier is product-policy + suitability logic is the product's), RR-2
  (cite RTS 25 / Reg. (EU) 2017/574 with a forward-note that the citation moves
  under the MiFIR review), RR-3 (ECSPR article mapping + reuse, no ECSPR-specific
  primitive), RR-4 (the `adjtimex` `maxerror` → `max_divergence` reading), RR-5
  (the three trusted-time deferrals stay deferred for v1). The MiFID II and ECSPR
  matrix rows **drop their `[assumed]` markers** — those mappings are now
  confirmed. No code change.

### Added
- **`Money<const SCALE: u32>` — currency-tagged amounts over `Decimal`** (ADR
  0020), in `themelio-primitives`. A `Decimal<SCALE>` working-precision amount +
  a runtime ISO-4217 `Currency`, with three by-construction guarantees: currencies
  can't be silently mixed (add/sub of different currencies is `Err`, never a
  coercion), the currency can't be dropped, and a split can't create/destroy money
  (`allocate`/`allocate_weighted` sum back to the original exactly, by a
  largest-remainder rule). Construction validates `SCALE ≥ currency.minor_units()`.
  Scalar `mul_round`/`div_round` (Money × `Decimal`) + `round_to_minor_units` take
  explicit `RoundingMode`; `Display` is `"12.3400 EUR"`; optional serde as
  `{amount: string, currency: code}` (never a float). `Currency` is a curated
  `#[non_exhaustive]` ISO-4217 enum (scale 0/2/3) with a `const` minor-unit table.
  Adds `Decimal::round_to_scale` (round to a runtime number of fractional digits).
  (ADR 0020 was built ahead of its M2/Compass deferral at the owner's direction.)
- **`Decimal<const SCALE: u32>` — exact decimal fixed-point spine primitive**
  (ADR 0019), in `themelio-primitives`. A signed `i128` mantissa read as
  `mantissa × 10^(-SCALE)`: bounded, fixed-scale, base-ten-exact (the COBOL model)
  for monetary amounts, thresholds, rates, and ratios — `f64`/binary fixed-point
  are decimal-inexact. Scale is type-level (a mismatch is a compile error; same-
  scale add/sub/compare are exact + lossless); lossy `mul_round`/`div_round`/
  `rescale` take an explicit output scale + `RoundingMode` (7 modes; no silent
  default) and return `Result`. Strict `Display`/`FromStr` round-trip; optional
  serde-as-string (`serde` feature, default-off — the spine stays `no_std` +
  dependency-free). Safe-math throughout; `Money`/currency is a future profile.
- **M5.4 — `themelio-api-axum`, the HTTP/JSON adapter** (ADR 0018) — the first
  adapter, exposing a `Runtime<M>` over HTTP. `Api::new(Arc<Runtime>, origin)`,
  `.route::<Op>(method, path)`, `.into_router() -> axum::Router`. Per route the
  adapter owns JSON body → `Op`, `runtime.call`, `Output` → JSON, origin
  extraction (pluggable; `anonymous_origin` helper takes the correlation from the
  inbound W3C `traceparent`), the `traceparent` edge, and `DispatchError` → HTTP
  status (401/400/404/500). `axum`/`tower`/`hyper` are owned by — and confined
  to — this crate (the canary stays clean; no other crate's API gains an axum
  type); no TLS feature (deny-clean). Module ops opt into serde; the runtime and
  spine stay serde-free. Facade `api-axum` feature. (`into_router` returns an
  `axum` 0.8 `Router` — the crate's API tracks `axum`'s version.)
- **M5.3 — DORA Art. 19 major-incident reporting** (ADR 0017) — the last PLANNED
  matrix row; **every framework row is now live**. A spine `ReportingDeadline`
  (`themelio-compliance`) mirroring `RetentionPolicy`: a `Copy` window + safe-math
  `is_overdue(now, detected)` predicate over `TrustedInstant`. The
  `Severity::Critical` reporting threshold is the existing ordered `Severity`
  (product policy), and the incident is recorded via the existing audit chain — so
  **no `themelio-incident` crate** (the matrix placeholder is retired; one
  primitive + one consumer, per rule-of-three + the ECSPR no-crate precedent).
  Proven end-to-end in `themelio-audit/tests/compliance_dora_incident.rs`
  (24h deadline + attributable, chain-verified evidence).
- **M5.2 — Postgres backend: subject-erasure + encryption-at-rest** (ADR 0016),
  completing the backend's GDPR rows. `PostgresBackend::create_for_subject` tags
  a row with a `DataSubjectId` and `erase_subject` does one indexed hard delete
  (Art. 17) — the durable-backend optimization of the product's `purge` fan-out
  (inherent, rule-of-three; the base `Backend` trait and `MemoryBackend` are
  unchanged). `with_encryption(Secret<[u8; 32]>)` enables AEAD encryption-at-rest
  (XChaCha20Poly1305, random 24-byte nonce via `getrandom`) of the value column
  (Art. 32): **encrypt-all-when-keyed** — every value is encrypted at rest, keys
  stay plaintext (the `Pii<_,Sensitive>` marker is lost at the byte boundary, so
  selective-by-sensitivity isn't possible without re-coupling; classification
  stays type-level in the product). New `PostgresError::Crypto`. The last two
  Postgres matrix rows are now live.
- **M5 opened (production hardening → 1.0).** First increment:
  `themelio-storage-postgres` (ADR 0015) — the first library crate with a hard
  `tokio` + `sqlx` dependency (sanctioned; the `Backend` trait stays
  executor-agnostic). A durable `PostgresBackend<C: Clock>` implementing
  `Backend` (CRUDP, clock-stamped writes), `ErasableBackend`
  (soft-delete/purge/tombstone), and `RetentionBackend` (apply_retention) over
  the runtime sqlx query API — minimal features (`runtime-tokio`, `postgres`,
  **no TLS** so the dep tree stays OpenSSL/`ring`-free and `cargo deny`-clean).
  Compliance tests are env-gated on `DATABASE_URL` (skip without a DB; a CI
  Postgres service runs them). Matrix: the GDPR Art. 5(1)(e) persistent-backend
  CRUDP + retention rows are now live. `erase_subject` (Art. 17) +
  encryption-at-rest (Art. 32) are deferred to M5.2. Facade `storage-postgres`
  feature.
- Greenfield rebuild on the two-tier **spine / hosted-runtime** architecture
  (ADR 0001). Spine crates `themelio-foundation`, `themelio-compliance`,
  `themelio-primitives` are `#![no_std]`, synchronous, dependency-free.
- Trusted time in the spine: `TrustedInstant` + `Traceability` with a
  `max_divergence` bound; `TimeSource` port renamed to `Clock` (ADR 0002).
- Hasher-parametric audit chain: chain logic generic over a `Hasher` port,
  BLAKE3 as the hosted default (ADR 0003).
- Per-layer column in the compliance matrix; MiFID II and ECSPR framework
  sections (rows pending domain-owner verification).
- Dual licensing under Apache-2.0 OR MIT.
- **M1 — trusted-time + audit-chain vertical.** Spine (`themelio-foundation`):
  `time` (`WallClock`, `MonotonicNanos`, `SyncSource`, `Traceability`,
  `TrustedInstant`, the `Clock` port, `MockClock`), `correlation`
  (`CorrelationId`), `origin` (`PrincipalId`, `OriginSnapshot`), and `audit`
  (`Hasher` port, `AuditRecord`, `AuditEntry<H>`, deterministic canonical
  encoding, `verify_chain`, `ChainError`, the `AuditLogger` port). Entry shape
  and canonical encoding specified in ADR 0004.
- `themelio-clock` (runtime): hosted `SystemClock` deriving its `Traceability`
  bound from the kernel NTP discipline (`adjtimex` `maxerror`), per RR-4.
- `themelio-audit` (runtime): `Blake3` `Hasher` impl and `FileAuditLogger`, a
  file-backed `AuditLogger` that reconstructs and re-verifies its chain on
  reopen.
- `themelio-compliance-matrix-test`: the load-bearing matrix gate enforcing
  `docs/compliance.md` ↔ on-disk `compliance_*.rs` sync; wired into CI. The
  trusted-time + audit rows are now live; rows for not-yet-built primitives are
  marked `PLANNED`.
- Facade `audit` and `clock` features re-exporting the two new runtime crates.
- **M2 — Compass thin vertical.** `examples/compass-slice`, a GRC consumer slice
  proving the spine grew no product-shaped type (the `Control`/`ComplianceReport`
  catalogue lives in the consumer, asserting the RTS 25 divergence predicate over
  a real audit chain). Guide chapter `docs/guide/building-a-consumer.md`.
- **M3 Phase 1 — the spine seam.** `themelio-foundation`: `event::Event` (RTM
  event marker), `error::DispatchError` (`#[non_exhaustive]`, composable via
  `Into<DispatchError>`, with a module-tagging constructor), `origin::OriginTrait`
  + `origin::BaseOrigin<P>` (System/Service/User/Anonymous, `#[non_exhaustive]`),
  and the `config::Config` dependency-injection seam trait. Trait definitions
  only; implementations live with consumers. (Generic origin→`OriginSnapshot`
  attribution is deferred to the dispatch design — ADR 0005.)
- **M3 Phase 2 — the hosted runtime tier (ADR 0005).** `themelio-runtime`:
  `Module` + `DispatchAsync<Op>` (operation-keyed async dispatch), `Context`
  (the wired clock + audit ports), `RuntimeBuilder`/`Runtime` composition, and
  `Hooks` (defaulted async lifecycle). `themelio-storage`: the async CRUDP
  `Backend` trait + `Page`. `themelio-storage-memory`: an in-memory `Backend`.
  The runtime trait crates are **executor-agnostic** (no async-runtime
  dependency); tokio lives at the service edge. Facade `runtime`/`storage`/
  `storage-memory` features. Demo: `examples/minimal-service`, a ledger RTM
  composed via `RuntimeBuilder` that reads the clock, mutates storage with safe
  math, and records an attributed BLAKE3 audit chain.
- **M4 increment 1 — the spine compliance vocabulary (ADR 0007, 0008).**
  `themelio-foundation`: `secret` (`Zeroize` port + `Secret<T>` — redacted
  `Debug`, scrub-on-drop, never `Serialize`/`Display`) and `pii` (`PiiCategory`
  + `Pii<T, C>` — category-showing-redacting `Debug`, transparent serde under
  the feature). `themelio-compliance`: `Severity`/`IncidentClass`/`Nis2Class`
  (ordered, `#[non_exhaustive]`), `DataSubjectId`, the `Erasable` trait surface,
  and the GDPR category markers `Personal`/`Pseudonymous`/`Sensitive`. New
  optional, default-off `serde` feature on both spine crates (the default/kernel
  build stays dependency-free). Matrix: the GDPR PII/secret, ISO A.5.34,
  DORA/NIS2 classification, and GDPR Art. 17 trait-surface rows are now live.
- **M4 increment 2 — GDPR erasure in storage (ADR 0009).** `themelio-storage`
  gains a `Tombstone` and an `ErasableBackend: Backend` trait — `soft_delete`
  (leaves a tombstone recording the deleting origin: Art. 5(1)(e) + Art. 30),
  `purge` (hard-erase a key set: Art. 17), and `tombstone` (inspect the record).
  The base byte-CRUDP `Backend` is unchanged. `themelio-storage-memory`
  implements it (`Entry { Live | Tombstoned }`; reads/lists skip tombstones).
  Matrix: the Art. 17 fan-out, Art. 30 tombstone-attribution, and the
  soft-delete + CRUDP-invariant (proptest) rows are now live. Retention-by-age
  and the Postgres backend stay `PLANNED`.
- **M4 increment 3 — GDPR retention-by-age (ADR 0010).** `themelio-compliance`
  gains `RetentionPolicy` (a `#[non_exhaustive]`, `Copy` max-age value with an
  `is_expired` predicate). `themelio-storage` gains a `RetentionBackend: Backend`
  trait (`apply_retention(now, policy) -> usize`). `themelio-storage-memory` is
  now generic over its clock — `MemoryBackend<C: Clock = NoClock>` stamps a
  write-time on each write and sweeps expired entries to tombstones;
  `MemoryBackend::new()` is unchanged (uses `NoClock`, retention is a no-op),
  `with_clock` injects a real clock. Matrix: both GDPR Art. 5(1)(e) retention
  rows are now live. The Postgres durable sweep stays `PLANNED`.
- **M4 increment 4 — `themelio-password` (Argon2id, ADR 0011).** A new
  runtime-tier crate with `Argon2Password` (Argon2id v19, library-default
  params) — the authentication knowledge factor. `hash`/`verify` take the
  plaintext as the spine's `Secret<Vec<u8>>` (zeroized, never logged/serialised)
  and return a typed `PasswordError` (`Mismatch`/`Malformed`/`Hashing`) — no
  panics. A concrete type, not a port (rule of three). Enabled via the facade
  `password` feature. Matrix: GDPR Art. 32 (×2), DORA Art. 9, ISO 27001 A.8.5,
  and the ENISA Argon2id rows are now live. MFA + the PSD2 SCA auth flow stay
  `PLANNED`.
- **M4 increment 5 — `themelio-mfa` (possession factor, ADR 0012).** A new
  runtime-tier crate with the `MfaMechanism` trait and a concrete
  `EmailCodeMechanism` — an OS-RNG numeric code (4–9 digits, zero-padded),
  storing only `H(code‖salt)` under `Blake3` with a fresh per-challenge salt
  (PSD2 dynamic linking); the plaintext is a `Secret<Vec<u8>>` and `verify` is
  constant-time (`subtle::ConstantTimeEq`, PSD2 independence). Typed `MfaError`,
  no panics. Enabled via the facade `mfa` feature. Matrix: DORA Art. 9, NIS2
  Art. 21(2)(j), PSD2 Art. 4(1)(b)/5/6, and the ENISA MFA rows are now live. The
  PSD2 SCA auth-flow orchestration (`themelio-auth`) stays `PLANNED`.
- **M4 increment 6 — `themelio-auth` (PSD2 SCA flow, ADR 0013).** A new
  runtime-tier crate with `Auth<M: MfaMechanism>`, composing the password
  (knowledge) and MFA (possession) factors into a stateless two-call login flow:
  `login_initiate` checks the password + issues a challenge, `login_complete`
  verifies the response. Library-mediated — it takes `now`, returns the
  `login_initiate`/`login_complete` `AuditRecord`s for the caller to log, and
  the caller supplies credentials (`StoredCredential`) and persists the
  `LoginPending`. The unknown-subject path runs an equivalent-cost Argon2 warmup
  (constant-time, PSD2 Art. 6 — no email enumeration). Typed `AuthError`
  (`Expired`/`MfaMismatch`/`MfaUnavailable`). Enabled via the facade `auth`
  feature. Matrix: PSD2 Art. 4(1)(a) + Art. 6 rows are now live; the ECSPR
  onboarding row stays `PLANNED` + `[assumed]` (RR-3).
- **M4 increment 7 — W3C trace context (ADR 0014).** Spine
  (`themelio-foundation`): a new `SpanId` (8-byte W3C parent-id) alongside
  `CorrelationId`, with a lowercase-hex round-trip (`Display` + `FromStr`, typed
  `HexError`) for both — the byte API and audit canonical encoding are unchanged.
  New runtime crate `themelio-tracing`: `TraceContext` + a total W3C
  `traceparent` parser/formatter (`00-<32hex>-<16hex>-<2hex>`, typed
  `TraceParentError`, never panics; rejects bad version/hex and the W3C all-zero
  ids). Executor-agnostic by default; an opt-in `tokio` feature adds a
  task-local current-context carrier. Enabled via the facade `tracing` feature.
  Matrix: the DORA Art. 17 correlation + cross-service-trace + robustness rows,
  ISO 27001 A.8.16, and the ENISA trace-identifier rows are now live.
- **M4 increment 8 — foundation attribution + chain-integrity coverage.**
  Test-only (no new code/API): `compliance_origin.rs` proves the `BaseOrigin<P>`
  origin kinds + `principal()` identity binding + `OriginSnapshot` attribution
  on `AuditRecord`; `proptest_chain.rs` proves `verify_chain` detects tampering
  at any position. Matrix: GDPR Art. 30, DORA Art. 17 + Art. 32, and eIDAS
  Art. 24a rows are now live (the Art. 17/24a rows reworded from the
  never-implemented `OriginTrait::kind`/`::principal` to the actual `BaseOrigin`
  API — principal access is deliberately concrete on `BaseOrigin`, per ADR 0005).
- **M4 increment 9 — ECSPR framework coverage.** Test-only (no new code/API):
  the four ECSPR rows now demonstrate "primitives profile over frameworks" by
  reusing existing primitives — `compliance_ecspr_onboarding.rs` (Art. 21:
  Auth-gated, attributable acknowledgement), `compliance_ecspr_reflection.rs`
  (Art. 22: a divergence-bounded reflection deadline over `TrustedInstant`),
  `compliance_ecspr_kiis.rs` (Art. 23–24: hash-chained KIIS version history), and
  `compliance_ecspr_records.rs` (Art. 26: attributed, tamper-evident WORM records
  via the audit chain). Rows go live **but stay `[assumed]`** — RR-3 (the ECSPR
  article→primitive mapping) remains open, to be confirmed before the 1.0 tag.
- **M4 increment 10 — MiFID II coverage (completes the 8-framework coverage).**
  Test-only: record-keeping (Art. 16(6), `compliance_mifid_records.rs`) reuses
  the append-only hash-chained `FileAuditLogger` (durable/retrievable/integrity-
  protected via reopen-verify) + `OriginSnapshot` — **no new `Sealed` primitive**
  (the chain is the WORM guarantee, same reuse as ECSPR Art. 26; the Art. 16(6)
  row is reworded to drop the never-built "via `Sealed` semantics"); suitability
  (Art. 25, `compliance_mifid_suitability.rs`) records an attributable, trusted-
  time-stamped outcome (the assessment logic is product policy). Rows go live
  **but stay `[assumed]`** — RR-1 (article mapping + divergence tier) and RR-2
  (RTS 25 citation) remain open, to be confirmed before the 1.0 tag. All eight v1
  frameworks now have live matrix coverage.

### Changed
- `themelio-foundation` is now the `no_std` spine, not a std/async "kernel".
  The async `Dispatch`/`DispatchAsync`/`Backend` traits move to the runtime tier.
- `themelio-storage` now depends on `themelio-foundation` (for `OriginSnapshot`
  in tombstone attribution) and `themelio-compliance` (for `RetentionPolicy`);
  the base `Backend` trait stays byte-pure (ADR 0009/0010).
- `themelio-storage-memory`'s `MemoryBackend` is now generic over its clock
  (`MemoryBackend<C: Clock = NoClock>`); `MemoryBackend::new()` is source-
  compatible (resolves to `MemoryBackend<NoClock>`).

### Removed
- **The WASM Component Model tier (`themelio-wit`/`-interfaces`/`-wasm-guest`/
  `-wasm-host`) is rejected and removed (ADR 0006).** It was scaffold-only
  (never built). RTM module isolation is a deployment concern, provided by a
  process/container boundary — the sidecar transport plus podman — not an
  in-process WASM sandbox. The `wasm-component` CI job and the WIT release steps
  are removed; `wasmtime` stays in the spine-purity denylist as a defensive guard.
