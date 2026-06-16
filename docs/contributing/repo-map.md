# Repo map — where everything lives

When you cannot find something, start here. This describes the current tree and
flags what is planned (added via the add-a-crate procedure — one of the
agentic procedures the AI-assisted workflow uses; see
[`ai-assisted-development.md`](ai-assisted-development.md) and the example set in
[`ai-examples/`](ai-examples/)), so the map stays honest as the library grows
from the spine outward.

## Top level

```
themelio/
├── CLAUDE.md              # the enforceable rulebook (the law)
├── CONTRIBUTING.md        # onboarding entry point + reading path
├── README.md              # public-facing intro + crate list
├── Cargo.toml             # workspace root: members, shared lints, MSRV
├── clippy.toml            # workspace clippy config: doc-valid-idents (MiFID, eIDAS)
├── rust-toolchain.toml    # pins the toolchain (1.86) + components
├── deny.toml              # cargo-deny: license + advisory policy
├── CHANGELOG.md           # release notes
├── LICENSE-APACHE         # } dual license
├── LICENSE-MIT            # }
├── crates/                # all Rust crates (see below)
├── examples/              # consumer example crates (not published, not themelio-prefixed)
├── boilerplates/          # copyable starting points for a standard (the middle layer; empty today)
├── docs/                  # all prose docs (see below)
└── .claude/               # the maintainer's Claude Code setup — one supported AI tool (see below)
```

`.gitea/workflows/ci.yml` holds the pipeline; the work repo is Gitea, GitHub is
a publish-only mirror.

## `crates/` — the code

Present today (the spine, the first runtime-tier crates, the matrix gate, and
the facade):

| Crate | Tier | What it holds |
|---|---|---|
| `themelio-foundation` | spine | The compliance vocabulary. Live modules: `time` (`Clock`, `TrustedInstant`, `Traceability`, `MockClock`), `correlation` (`CorrelationId`, and now its 8-byte sibling `SpanId` plus a lowercase-hex `Display`/`FromStr` round-trip — typed `HexError`, total/safe-math — for both; the W3C trace-id/parent-id transport form, ADR 0014), `origin` (`PrincipalId`, `OriginSnapshot`), `audit` (the `Hasher` port, `AuditRecord`/`AuditEntry<H>`, canonical encoding, `verify_chain`, the `AuditLogger` port), `secret` (the `Zeroize` *port* + best-effort safe impls, `Secret<T>` — redacted `Debug`, `expose_secret`, scrub-on-drop, never serde/`Display`; ADR 0007), `pii` (the mechanism-neutral `PiiCategory` trait + `Pii<T, C>`; ADR 0008). Optional, default-off `serde` feature (transparent `Pii` round-trip; `Secret` stays non-serde). The `Config` seam and `DispatchError` land in later milestones. Compliance coverage now includes attribution (`compliance_origin` — `BaseOrigin` kinds + `OriginSnapshot` frozen on `AuditRecord`) and chain-integrity (`proptest_chain` — `verify_chain` detects tampering at any position). |
| `themelio-compliance` | spine | The regulatory taxonomy, now populated: classification (`Severity`/`IncidentClass`/`Nis2Class` — ordered, append-only, `non_exhaustive`), `DataSubjectId`, the `Erasable` trait (subject id + `erase`; the backend fan-out is deferred — ADR 0008), the GDPR category markers `Personal`/`Pseudonymous`/`Sensitive` (which impl the foundation `PiiCategory`), the `retention` module (`RetentionPolicy` — a `Copy`, `non_exhaustive` `max_age: Duration` value with `is_expired(now, written)`; the spine carries the value + predicate, the product picks the duration — ADR 0010), and its sibling `reporting` module (`ReportingDeadline` — the mirror-image `Copy`, `non_exhaustive` `window: Duration` value with a safe-math `is_overdue(now, detected)` predicate over `TrustedInstant`; mechanism-neutral, so it serves DORA Art. 19's 24h window, NIS2 Art. 23, etc. — ADR 0017). Same optional, default-off `serde` feature (forwards to foundation's). The *one* spine crate allowed regulation-flavoured names — but they are data, not policy. |
| `themelio-primitives` | spine | The `Get<T>` parameter pattern and safe-math newtype helpers — and now a real numeric primitive (no longer a placeholder): `Decimal<const SCALE: u32>` (ADR 0019), a bounded, fixed-scale, base-ten-**exact** decimal fixed-point (signed `i128` mantissa = `mantissa × 10^(-SCALE)`, the COBOL `PIC` model) for monetary amounts, regulatory thresholds, rates, and ratios. Scale is **type-level**: same-scale add/sub/compare are exact + lossless and cross-scale is a compile error; lossy ops (`mul_round`/`div_round`/`rescale`) take an explicit output scale + `RoundingMode` (7 modes, `HalfEven` default) and return `Result`. Safe-math throughout (no `impl Add`); strict `Display`/`FromStr`; optional, default-off `serde` feature (serialises as a **string**, never a JSON number). Now also ships the `Money<const SCALE: u32>` profile built on `Decimal` (ADR 0020): a `Decimal<SCALE>` working-precision amount + a runtime ISO-4217 `Currency` (a curated `#[non_exhaustive]` enum, scales 0/2/3, `code()`/`minor_units()`/`from_code()`). Three by-construction guarantees — currencies can't be silently mixed (cross-currency add/sub → `Err`, never a coercion), the currency can't be dropped, and a split (`allocate`/`allocate_weighted`) sums back to the original exactly (largest-remainder). Construction validates `SCALE ≥ currency.minor_units()` (working precision may exceed the minor unit, never fall short — `Money::<1>` of EUR is rejected); scalar `mul_round`/`div_round` (`Money` × `Decimal`, **not** `Money` × `Money`) + `round_to_minor_units`, all with explicit `RoundingMode`; `Display` `"12.3400 EUR"`; serde as `{amount: string, currency: code}` (never a float). FX/conversion, locale formatting, and sub-minor-unit pricing (a price is a `Decimal`; quantity × price → `Money`) are deferred. Walked through in the guide's [Exact decimal arithmetic](../guide/exact-decimal.md) chapter. |
| `themelio-clock` | runtime | Hosted `SystemClock` implementing the spine `Clock` port: reads `CLOCK_REALTIME`/`CLOCK_MONOTONIC` and derives its `Traceability` bound from the kernel NTP discipline via `adjtimex` (RR-4). Linux-only for v1; guarded `unsafe` FFI over `libc`. |
| `themelio-audit` | runtime | Concrete audit ports: `Blake3` (the hosted-default `Hasher`) and `FileAuditLogger` (append-only, BLAKE3-chained, flush+fsync per append; re-verifies the chain on `open`). MiFID II is now demonstrated here as test-only reuse — `tests/compliance_mifid_records.rs` (Art. 16(6)) shows durable/retrievable/integrity-protected/attributable record-keeping over the append-only hash-chained `FileAuditLogger` + `OriginSnapshot` (the chain *is* the WORM guarantee — no `Sealed` type), and `tests/compliance_mifid_suitability.rs` (Art. 25) records the assessment outcome as an attributable, trusted-time-stamped `AuditRecord` (the assessment logic stays product policy); no new type, and the rows' mappings are now confirmed (RR-1/RR-2 accepted 2026-06-09, `[assumed]` markers dropped). This completes M4's per-framework coverage: all eight v1 frameworks (GDPR, NIS2, DORA, eIDAS 2.0, PSD2 SCA, ISO/IEC 27001, MiFID II, ECSPR) now have live matrix coverage. DORA Art. 19 major-incident reporting (M5.3) is now demonstrated here too — `tests/compliance_dora_incident.rs` proves it end to end by *reuse*: a `Severity::Critical` incident, the spine `ReportingDeadline` (24h `is_overdue`), and attributable audit-chain evidence; no new crate, no new type beyond the spine `ReportingDeadline` (ADR 0017). This flips the **last PLANNED matrix row** — every framework row is now live, **0 PLANNED**. The Postgres backend (M5.1) and its subject-erasure + encryption-at-rest (M5.2) are now DONE, as is the HTTP adapter `themelio-api-axum` (M5.4 — see its row below). With the review-register cleared (RR-1..5 accepted 2026-06-09), the remaining path to 1.0 is the `-sidecar` API edge plus the general `1.0` criteria. |
| `themelio-runtime` | runtime | The `Config` seam realised as a runnable runtime (ADR 0005). `Module` ties a type to its `Config`; `DispatchAsync<Op>` is one operation-keyed async handler (returns `impl Future + Send`); `Context<C>` lends the wired ports (`cx.now()` reads the `Clock`, `cx.record(rec)` appends to the `Audit` sink behind a `std::sync::Mutex`); `RuntimeBuilder::new(clock, audit, module).build()` wires + runs `on_boot` and yields a `Runtime`; `Runtime::call::<Op>(origin, op)` dispatches; `Hooks` (`on_boot`/`on_idle`/`on_migrate`/`on_shutdown`) are defaulted async lifecycle methods. **Executor-agnostic** — no `tokio` dependency; it only produces futures. |
| `themelio-storage` | runtime | The async CRUDP `Backend` trait (create/read/update/delete/paginate over byte keys + values) and `Page` (a `#[non_exhaustive]` struct of `entries`, with room for a future cursor). The base `Backend` stays byte-opaque and compliance-free; GDPR erasure is an opt-in `ErasableBackend: Backend` (`soft_delete(key, origin)` — Art. 5(1)(e)/30, tombstones the value but keeps attribution; `purge(keys)` — Art. 17 hard-erase, no trace; `tombstone(key)` — inspect the record) plus `Tombstone { origin: OriginSnapshot }`. This is the layer that depends on the spine (`themelio-foundation`, for `OriginSnapshot`, and now `themelio-compliance`, for `RetentionPolicy`); ADR 0009/0010. Retention-by-age is an opt-in `RetentionBackend: Backend` (`apply_retention(now, policy) -> usize` — sweeps expired entries to tombstones, returns the count swept; the base byte-CRUDP `Backend` is unchanged); ADR 0010. **Executor-agnostic** — no `tokio` dependency. |
| `themelio-storage-memory` | runtime | `MemoryBackend<C: Clock = NoClock>` (a `BTreeMap` behind a mutex; `MemoryError`) — an in-memory `Backend` for tests and cache-tier modules, now generic over its injected clock. Implements `ErasableBackend`: the store is `BTreeMap<Vec<u8>, Entry>` where an `Entry` is `Live | Tombstoned`; base read/paginate see only `Live`, `soft_delete` tombstones a live key (idempotent, keeps first attribution), `purge` hard-removes, `create` rejects a tombstoned (occupied) slot. Also implements `RetentionBackend`: each write is stamped with a `TrustedInstant` from the injected `Clock` (ADR 0002), and `apply_retention` sweeps entries older than `policy.max_age` to `System`-attributed tombstones (ADR 0010). `MemoryBackend::new()` is unchanged (→ `MemoryBackend<NoClock>`; `NoClock` is the safe default — far-future writes never expire, retention a no-op); `MemoryBackend::with_clock(clock)` injects a real clock for retention; `NoClock` is defined in this crate. Gains `themelio-foundation` (`OriginSnapshot`, `Clock`, `TrustedInstant`) and `themelio-compliance` (`RetentionPolicy`) dependencies and a `proptest` dev-dependency (ADR 0009/0010). |
| `themelio-storage-postgres` | runtime (backend) | `PostgresBackend<C: Clock>` — the first **durable** `Backend`, over PostgreSQL via `sqlx`. Mirrors `MemoryBackend<C>` (ADR 0010): the caller provides a `PgPool` + a `Clock` (which stamps a write-time so retention can sweep by age), `ensure_schema()` creates a single key-value table idempotently (`CREATE TABLE IF NOT EXISTS`; `key BYTEA PRIMARY KEY, value BYTEA, written_nanos INT8, tombstoned BOOL, tombstone_origin TEXT`). Implements `Backend` (CRUDP), `ErasableBackend` (soft-delete/purge/tombstone — live vs tombstoned is a row column, mirroring the in-memory `Entry`), and `RetentionBackend` (`apply_retention` sweeps to `System`-attributed tombstones). The **first library crate with a hard `tokio` + `sqlx` dependency** — sanctioned and confined: the runtime/backend tier is where async + sqlx live, the base `Backend` trait stays executor-agnostic, and `sqlx::*`/`tokio` types appear only in *this* crate's API (the canary excludes it). `sqlx` declared with minimal features (`runtime-tokio` + `postgres`, **no TLS** — a TLS feature pulls `ring`, off the `deny.toml` allow-list; TLS is the consuming app's feature, unioned in via Cargo) and the **runtime query API** (no `query!` macros / `.sqlx` cache, so it builds with no database). Now also does **backend-native subject erasure** (GDPR Art. 17) and **encryption-at-rest** (Art. 32), both as *inherent* methods (rule-of-three: one consumer → not promoted to a trait; the base `Backend` + `MemoryBackend` are untouched): `create_for_subject(key, value, &DataSubjectId)` tags a row via a nullable `subject_id` column and `erase_subject(&DataSubjectId) -> usize` does one indexed `DELETE` (the durable-backend optimization of the product's purge fan-out — the product still owns the `DataSubjectId→keys` index); `with_encryption(Secret<[u8;32]>)` enables AEAD value-column encryption — **encrypt-all-when-keyed** (the `Pii<_,Sensitive>` marker is lost at the byte boundary, so encrypt-all is the mechanism-neutral choice; keys stay plaintext so lookup/paginate/erase work; transparent round-trip; `XChaCha20Poly1305` stays internal). New `PostgresError::Crypto`; adds `chacha20poly1305` + `getrandom` deps (confined to this crate; spine untouched). No TLS in the kit (deployment concern; transport ≠ at-rest). ADR 0016. Depends on `themelio-storage` + `themelio-foundation` + `themelio-compliance` (spine, for `DataSubjectId`) + `sqlx` + `tokio`. Compliance tests are **env-gated on `DATABASE_URL`** (skip without a DB; CI provides a Postgres service — see `testing-and-review.md`). Gated behind the facade `storage-postgres` feature. ADR 0015. |
| `themelio-password` | runtime | The authentication **knowledge factor**: a *concrete* `Argon2Password` (Argon2id v19, library-default cost params) — `new()`, `hash(&Secret<Vec<u8>>) -> Result<String, PasswordError>` returning the PHC string to store, `verify(&Secret<Vec<u8>>, &str) -> Result<(), PasswordError>` (constant-time; `Mismatch`/`Malformed`/`Hashing`, never panics — GDPR Art. 32). Plaintext crosses the API as the spine's `Secret<Vec<u8>>` (zeroized, never serialised); salt is OS-random per hash. **Concrete, not a spine port** (rule of three — like `SystemClock` is a concrete `Clock` impl); a `PasswordHasher` port waits for a second hasher. Depends only on the spine (`themelio-foundation` for `Secret`) plus `argon2`. Synchronous (CPU-bound, no async runtime). Gated behind the facade `password` feature. ADR 0011. `themelio-auth` (PSD2 SCA orchestration of password + MFA) builds on it — now present, below. |
| `themelio-mfa` | runtime | The authentication **possession factor**: the `MfaMechanism` trait (the possession-factor abstraction `themelio-auth` will compose over — `issue()` returns an `Issued { secret: Secret<Vec<u8>>, challenge }`, `verify(&challenge, &response)` checks constant-time; associated `Challenge`/`Error`) plus one *concrete* `EmailCodeMechanism` — an email-delivered numeric code that pins `Blake3` (like `FileAuditLogger`). `EmailCodeMechanism::new(digits)` issues a zero-padded decimal code from OS randomness (`getrandom`, rejection-sampled to avoid modulo bias) and stores only `EmailChallenge { salt, hash }` = `H(code‖salt)` with a fresh per-challenge salt (PSD2 Art. 5 dynamic linking); the plaintext code is a `Secret<Vec<u8>>` (zeroized, never persisted/logged — ADR 0007). `verify` compares via `subtle::ConstantTimeEq` (PSD2 Art. 6 independence, no timing leak). A **fast** hash (Blake3) is correct here — codes are ephemeral, single-use, rate-limited — unlike a password's slow Argon2. Typed `MfaError` (`Mismatch`/`Rng`), `#[non_exhaustive]`, no panics. Depends on the spine (`themelio-foundation`: `Secret`, the `Hasher` port) + the runtime sibling `themelio-audit` (`Blake3`) + `subtle` + `getrandom` (all permissive). Synchronous (no async runtime). Gated behind the facade `mfa` feature. Code *delivery* (email) and *expiry/TTL* are the consumer's / `themelio-auth`'s job, not this crate's. ADR 0012. |
| `themelio-auth` | runtime | The PSD2 **SCA login flow**: `Auth<M: MfaMechanism>` composing the `themelio-password` knowledge factor (a concrete `Argon2Password`) and the `themelio-mfa` possession factor (a generic `M`) into one flow (Art. 4(1)(a)). **Library-mediated** — takes `now: TrustedInstant` + a `CorrelationId` and *returns* `AuditRecord`s for the caller to append to its own `AuditLogger` (no owned clock/audit sink/session store); the caller looks up credentials (identity is product policy — Keycloak/LDAP) and passes `Option<StoredCredential>`. **Stateless, two-call**: `login_initiate(now, correlation, email, password, stored)` checks the password and (on success) issues an MFA challenge, returning a `LoginOutcome` (`Challenged { subject, code, pending }` or `Rejected`) + the initiate record — the caller emails the `Secret<Vec<u8>>` code, persists the `LoginPending`, logs the record; `login_complete(now, correlation, &pending, response)` checks the TTL deadline + verifies the MFA response, returning `Result<Authenticated, AuthError>` + the complete record. **Constant-time over unknown subjects** (Art. 6): an unknown email runs an equivalent-cost `Argon2Password::hash` warmup (discarded) so timing can't enumerate registered emails, and yields the same `Rejected` as a wrong password (response + timing channels both closed; a rejected login is an *outcome*, not an error). TTL via a `deadline` = `now + challenge_ttl` (safe-math `checked_add`, saturating on overflow); typed `AuthError { Expired, MfaMismatch, MfaUnavailable }`, `#[non_exhaustive]`, no panics. Depends only on the spine (`themelio-foundation`) + `themelio-password` + `themelio-mfa` — no `-runtime`/`-clock`/`-audit` coupling. Synchronous. Gated behind the facade `auth` feature. ADR 0013. ECSPR investor onboarding (also Auth-gated) is now demonstrated here as test-only reuse — `tests/compliance_ecspr_onboarding.rs` (Art. 21) shows an attributable, Auth-gated acknowledgement over the existing primitives, no new type; the 4 ECSPR matrix rows' mappings are now confirmed (RR-3 accepted 2026-06-09, `[assumed]` markers dropped). |
| `themelio-tracing` | runtime | W3C Trace Context. `TraceContext { trace_id, span_id, sampled }` over the spine trace identifiers, plus a total `traceparent` parser/formatter (`00-<32hex>-<16hex>-<2hex>`): the parser is total (typed `TraceParentError`, never panics) and rejects wrong shape/version, bad hex, and the W3C all-zero ids. **Executor-agnostic by default** — the parse/format core takes no async-runtime dependency; an opt-in `tokio` feature adds a `task_local!` current-context carrier (`scope`/`current`) for in-process propagation. Depends only on the spine (`themelio-foundation`, for `CorrelationId`/`SpanId`). Gated behind the facade `tracing` feature. The HTTP-header binding is the `themelio-api-axum` adapter's job (M5). ADR 0014. |
| `themelio-api-axum` | adapter (runtime tier) | The **first adapter**: exposes a `Runtime<M>` over HTTP/JSON. A typed dispatch router builder — `Api::new(Arc<Runtime<M>>, origin_extractor)` then `.route::<Op>(method, path)` per operation then `.into_router() -> axum::Router` (the consumer serves the router on its own tokio). Per route the adapter owns: JSON body → `Op`, `runtime.call`, `Output` → JSON, origin extraction, the inbound-`traceparent` edge, and `DispatchError` → HTTP status (`Unauthorized` → 401, `Invalid{message}` → 400 with the client-facing message, `UnknownModule` → 404, `Module{module,..}` → 500 with the module name only, source not echoed). Module ops opt into serde **per route** (`route::<Op>` adds `Op: DeserializeOwned` + `Output: Serialize`); the runtime + spine stay serde-free. Origin via a pluggable `Fn(&HeaderMap) -> Result<Origin, DispatchError>` extractor — auth/identity is the consumer's policy, and an extraction failure reuses the existing `Unauthorized` → 401 mapping (no new error type); the `anonymous_origin` helper builds `BaseOrigin::Anonymous`, taking the correlation from the inbound `traceparent`'s `trace_id` (unifying the W3C trace with the audit correlation) or a fresh `CorrelationId` (`getrandom`) when absent. **The first axum owner.** The architectural law forbids `axum::*`/`hyper::*`/`tower::*` only *outside* the owning crate, so returning an `axum::Router` is correct — this crate owns the idiom (the canary excludes it; no other crate may name those types), a documented coupling that tracks `axum`'s version, exactly like `sqlx` in `themelio-storage-postgres`. **No TLS feature** (a TLS feature pulls `ring`/OpenSSL, off the `deny.toml` allow-list; TLS is the consuming app's concern) and **no `tokio` feature** (the consumer serves the `Router`). No new compliance-matrix row — the adapter is transport, not a regulatory primitive. Depends on `themelio-runtime` + `themelio-foundation` + `themelio-tracing` (inward) + `axum`/`serde`/`serde_json`/`getrandom`. Gated behind the facade `api-axum` feature (re-exported as `themelio::api_axum`). Walked through in the guide's [Wiring an adapter](../guide/wiring-an-adapter.md) chapter. ADR 0018. |
| `themelio-compliance-matrix-test` | tooling | Workspace-only (`publish = false`): the matrix gate. Asserts every live test reference in `docs/compliance.md` exists on disk and every on-disk `compliance_*.rs`/`proptest_*.rs` is referenced live. Now wired into CI. |
| `themelio` | facade | Feature-gated re-exports. Consumers depend on this or on member crates directly. M3 adds the `runtime`/`storage`/`storage-memory` features (`storage-memory` implies `storage`). |

Planned (commented in `Cargo.toml`, added as their primitives land): the last of
the runtime tier — the API edge `-sidecar` (the HTTP adapter `-api-axum` is now
present, above, alongside `-tracing` and `-storage-postgres`). The
authentication tier is now complete as a login flow (`-password`, `-mfa`,
`-auth`, all present). Two frameworks need **no crate of their own** — both are
cross-crate *reuse demonstrations* of existing primitives, not parallel
hierarchies. **ECSPR** (EU Crowdfunding Reg. 2020/1503): onboarding in
`themelio-auth` (Art. 21), reflection-deadline in `themelio-runtime` (Art. 22,
over `TrustedInstant`), and KIIS version history + WORM records in
`themelio-audit` (Art. 23–24/26, the hash-chained audit log) — all test-only,
their mappings confirmed (RR-3 accepted 2026-06-09, `[assumed]` markers dropped). **DORA Art. 19** major-incident reporting follows
the same precedent: the placeholder `themelio-incident` crate is **retired** (it
never appeared in any `Cargo.toml`/publish table) in favour of the spine
`ReportingDeadline` primitive + the existing ordered `Severity` + the audit
chain, proven test-only in `themelio-audit` (ADR 0017). (The WASM Component Model tier was rejected and removed — ADR 0006;
module isolation is a deployment concern via the sidecar + container boundary.)
See `docs/architecture.md`'s "what lives where" table for the authoritative tier
assignment of each.

**Where `tokio` enters.** The runtime *trait* crates (`-runtime`, `-storage`)
are deliberately executor-agnostic: they only *produce* `impl Future + Send` and
take no async-runtime dependency, so they stay portable (the ADR 0005 rule — keep
it when adding runtime-tier trait crates). A hard `tokio` dependency is sanctioned
only where a crate genuinely drives I/O against a real async driver: the service
*edge* (the example binary, and the `-sidecar` API adapter when it lands), and the
durable backend `-storage-postgres`, which talks to PostgreSQL over `sqlx`
(ADR 0015). In each case the async dep is confined to that crate and does not leak
into the executor-agnostic trait surface above it. The HTTP adapter
`themelio-api-axum` is a deliberate exception in the other direction: it takes
**no** `tokio` feature, because it only *produces* an `axum::Router` and lets the
consumer's own tokio serve it (ADR 0018) — the same producer-not-driver posture
as the runtime trait crates.

**Rule of thumb for placement:** compliance vocabulary → spine; anything that
does I/O, is async, or pulls a third-party dep → runtime tier. When unsure, read
`docs/architecture.md` and apply the rule of three.

## `examples/` — consumer validation slices

Crates here are *consumers* of the library, not members of it. They depend on
the `themelio` facade exactly as a downstream product would, are deliberately
**not** `themelio-`prefixed, and set `publish = false`. They exist to keep the
spine honest by building a real vertical against it — the architecture's central
discipline (you profile over the spine, you do not grow it) only holds if
something proves it.

| Crate | Role |
|---|---|
| `compass-slice` | The **M2 falsification test**: a thin GRC (Compass-style) vertical that ingests business `Event`s into a BLAKE3 audit chain, defines a product `Control` catalogue, and asserts the MiFID II RTS 25 clock-divergence predicate over the chain via `Traceability::traceable_within`, producing a `ComplianceReport`. M1 surface only (`features = ["audit", "clock"]`), divergence predicate only (erasure awaits the M3/M4 classification + `Erasable` primitives). `cargo run -p compass-slice` prints a report; `cargo test -p compass-slice` runs the pass/fail/integrity tests. **The deliverable is the finding:** the spine grew no product-shaped type — `Event`, `Control`, `ComplianceReport`, and the regulation→tier mapping all live in the consumer as policy over mechanism-neutral primitives (RR-1: the tier is the product's call). Walked through in the guide's [Building a consumer](../guide/building-a-consumer.md) chapter; the product-vs-library distinction it embodies is in `docs/consuming-themelio.md`. |
| `minimal-service` | The **M3 definition-of-done demo**: a runnable service that composes a module on the hosted runtime and runs. A `Ledger` module declares a `LedgerConfig` (`SystemClock` + `FileAuditLogger` + `BaseOrigin<PrincipalId>`), holds its own `MemoryBackend`, and serves `Transfer` and `GetBalance` via `DispatchAsync`. A transfer reads balances with safe math (`checked_sub`/`checked_add`), persists, and records an attributed BLAKE3 audit entry through `cx.record`. `cargo run -p minimal-service` performs a transfer and prints balances; `cargo test -p minimal-service` asserts it deterministically. This is the example walked end to end in the guide's [Composing a service](../guide/composing-a-service.md) chapter, and the crate where `tokio` enters at the service edge (the runtime trait crates stay executor-agnostic). |

A new consumer example is added when a milestone needs to prove the spine
survives contact with a product shape; it follows the same posture (facade
dependency, not prefixed, `publish = false`).

## `boilerplates/` — copyable starting points (the middle layer)

The middle of the three-layer model ([ADR 0023](../adr/0023-boilerplate-layer.md),
detailed in [`../../boilerplates/README.md`](../../boilerplates/README.md)):
**building blocks** (the Themelio library) → **boilerplates** → **business
logic** (the developer's amended use-case). A boilerplate is a worked, copyable
implementation of a compliant flow for one standard, that a developer
**copies-and-amends** rather than depends on.

| Group | Role |
|---|---|
| `boilerplates/*` | A glob member group in the root `Cargo.toml`. Each member is **`publish = false`**, **leaf-only**, and **built only from the public API** (the `themelio` facade / the published crates — nothing a developer could not write by hand). The library **never** references them: dependencies are one-way (boilerplate → library), enforced by `layering-reviewer` and the `grep -RnE 'boilerplates/' crates/` canary (must be empty). They go to the **GitHub mirror** (demonstrations, not secrets) but **never to crates.io**, and they add **no compliance-matrix row** (a boilerplate consumes the matrix's primitives, it does not extend it). |

**Empty today, by design.** The directory holds the structure and conventions;
the first boilerplate lands **with the first real application, not before**
(likely an ECSPR onboarding flow, given Compass). See
[`../../boilerplates/README.md`](../../boilerplates/README.md) for the five rules
and the copy-ready dev-dependency pattern.

## `docs/` — the prose

| Path | Audience | Purpose |
|---|---|---|
| `README.md` | everyone | the documentation map |
| `architecture.md` | everyone | the reference mental model (two tiers, the seams) |
| `guide/` | consumers | developer guide — philosophy + how-to |
| `consuming-themelio.md` | product teams | per-project integration notes (EOS, Linux, Compass, Sovereign) |
| `contributing/` | contributors | this onboarding package |
| `compliance.md` | contributors | the load-bearing regulation → primitive → layer → test matrix |
| `adr/` | contributors | decision records (index in `adr/README.md`) |
| `review-register.md` | contributors | assumptions to confirm before `1.0` |
| `roadmap.md` | contributors | capability milestones + their DoD |
| `release-process.md` | maintainers | version tracks, publish order, the pre-tag checklist |
| `glossary.md` | everyone | term + acronym reference |

## `.claude/` — the maintainer's AI-tool setup (one supported tool)

`.claude/` is the maintainer's Claude Code setup — **one** supported AI tool, not
the assumed or only one. It is committed because it is the working configuration,
but the agentic workflow, the review roles, and copyable example configs **for any
tool** (Claude Code, OpenAI Codex, OpenCode, Cursor, …) live in
[`ai-assisted-development.md`](ai-assisted-development.md). For reference, this
instance holds:

| Path | What it is |
|---|---|
| `agents/` | Subagents wiring the review roles (tier discipline, Rust safety, compliance-matrix sync, API stability) + a docs-authoring role. |
| `skills/` | The procedures: milestone-kickoff, add-a-primitive, add-a-crate, cutting-a-release. |
| `commands/` | Slash commands that run the preflight gate, the canary greps, the compliance check, and the add-a-crate scaffold. |
| `hooks/` | A pre-edit guard (blocks std/async/unsafe in the spine) + an on-edit formatter. |
| `settings.json` | Wires the hooks; permissions allow cargo/git-read; **denies** `cargo publish` and `git push` (release is human-gated). |

## A test's home

Compliance tests live with their crate at
`crates/<crate>/tests/compliance_<topic>.rs` (or `proptest_<topic>.rs`), and
every one is referenced from `docs/compliance.md`. The path in the matrix is the
source of truth for where a test lives. `themelio-compliance-matrix-test`
enforces that the references and the files on disk stay in lockstep (see
`testing-and-review.md`); it is wired into CI, so a stray or unreferenced
compliance test fails the build.
