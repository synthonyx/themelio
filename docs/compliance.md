# Regulatory compliance matrix

This document maps each regulatory requirement Themelio explicitly addresses to
the primitive(s) that implement it, the **layer** that primitive lives in, and
the test file(s) that prove the implementation upholds the contract.

The matrix is **load-bearing**: `cargo test -p themelio-compliance-matrix-test`
parses this file, asserts every referenced test path exists on disk, and
asserts every `crates/*/tests/compliance_*.rs` and
`crates/*/tests/proptest_*.rs` is referenced here. Any drift fails CI.

## What is new in the rebuild

Three structural changes from the previous matrix, all consequences of the
spine / hosted-runtime split (see `architecture.md`):

1. **Layer column.** Every row now names the tier the primitive lives in:
   `spine` (`no_std`, shared with external consumers including EOS), `runtime`
   (async, hosted), `backend`, or `adapter`. The same primitive can satisfy
   different obligations across frameworks; the layer column is how we avoid
   false end-to-end confidence. A requirement met "by the spine" is met
   identically in a web service and in the EOS kernel; a requirement met "by a
   backend" is met only where that backend runs.
2. **Trusted time.** The time primitive is now `TrustedInstant` carrying a
   `Traceability` bound (ADR 0002), not a bare timestamp. MiFID II RTS 25 maps
   to `Traceability::Synced { max_divergence }`, and the bound is recorded in
   every `AuditEntry`.
3. **Hasher-parametric chain.** Audit-log integrity rows reference the
   `Hasher` port (ADR 0003), not a hardcoded BLAKE3. BLAKE3 is the hosted
   default; EOS chains the same logic under SHA-256.

## How the matrix grows (greenfield)

The rebuild starts from the spine and adds rows as primitives + tests land.
The matrix test enforces sync at every step, so a row appears here only once
its test file exists. The tables below are the **v1.0.0 target**; rows marked
`PLANNED` have no implementing test yet and must not be committed to the live
matrix until their test exists. Rows marked `[assumed]` carry a concrete,
best-judgment article → primitive mapping that the domain owner has **not yet
confirmed**; each is tracked in `docs/review-register.md` and must be resolved
before the `1.0` tag (the `[assumed]` marker drops when its register entry is
closed). `PLANNED` and `[assumed]` are orthogonal: the first is about whether a
test exists, the second about whether the mapping is confirmed.

## Scope and limitations

- **EU first, eight frameworks for v1.0.0:** GDPR, NIS2, DORA, eIDAS 2.0, PSD2
  SCA, ISO/IEC 27001, MiFID II, and ECSPR (Reg. 2020/1503). Implemented
  gradually. ENISA guidance appears where it reinforces the above.
- **Kit-level scope only.** Themelio provides the primitives; end-to-end
  compliance is the responsibility of the composing service / OS. The matrix
  is a *design aid and evidence index, not a compliance claim*.
- **Primitives profile over frameworks.** A spine primitive (audit chain,
  trusted time, classification, MFA) is referenced by multiple frameworks
  rather than duplicated per framework. If a framework needs a primitive the
  spine lacks, add the *primitive* (mechanism-neutral) and a new row — never a
  framework-named type in the spine.
- **Module isolation is a deployment concern, not a kit primitive.** An early
  draft mapped module isolation to an in-process WASM sandbox; that tier is
  rejected (ADR 0006). Isolation is provided at deployment by a process /
  container boundary (the sidecar transport plus podman) and is recorded in the
  product / Compass compliance story, not in this matrix.

## GDPR — General Data Protection Regulation (EU 2016/679)

| Article | Requirement (summary) | Layer | Kit primitive | Test file |
|---|---|---|---|---|
| Art. 4(1) | Definition of personal data | spine | `Pii<T, Personal>` | `crates/themelio-foundation/tests/compliance_pii.rs` |
| Art. 4(5) | Pseudonymisation | spine | `Pii<T, Pseudonymous>` | `crates/themelio-foundation/tests/compliance_pii.rs` |
| Art. 5(1)(e) | Storage limitation — retention policy + expiry predicate | spine | `RetentionPolicy` (max-age, `is_expired`) | `crates/themelio-foundation/tests/compliance_classification.rs` |
| Art. 5(1)(e) | Storage limitation — retention sweep | backend | `RetentionBackend::apply_retention` (`MemoryBackend`, clock-stamped writes) | `crates/themelio-storages/tests/compliance_retention_memory.rs` |
| Art. 5(1)(e) | CRUDP soft-delete preserves the deletion record | backend | `ErasableBackend::soft_delete` (leaves a `Tombstone`) | `crates/themelio-storages/tests/compliance_crudp_memory.rs` |
| Art. 5(1)(e) | CRUDP invariants under arbitrary sequences | backend | `Backend` + `ErasableBackend` semantics | `crates/themelio-storages/tests/proptest_crudp_memory.rs` |
| Art. 5(1)(e) | CRUDP semantics on a persistent backend | backend | `PostgresBackend` CRUDP + `ErasableBackend` (soft-delete/purge) impl | `crates/themelio-storages/tests/compliance_crudp_postgres.rs` |
| Art. 5(1)(e) | Retention sweep against a persistent backend | backend | `PostgresBackend::apply_retention` | `crates/themelio-storages/tests/compliance_retention_postgres.rs` |
| Art. 9 | Special-category personal data | spine | `Pii<T, Sensitive>` | `crates/themelio-foundation/tests/compliance_pii.rs` |
| Art. 9 | Audit-trail retrievability (re-serialisation) | spine | `AuditEntry` | `crates/themelio-foundation/tests/compliance_audit_entry.rs` |
| Art. 17 | Right to erasure — trait surface | spine | `Erasable` (trait; backend fan-out deferred) | `crates/themelio-foundation/tests/compliance_classification.rs` |
| Art. 17 | Right to erasure — fan-out against a real backend | backend | `ErasableBackend::purge` over a key set | `crates/themelio-storages/tests/compliance_erasure_memory.rs` |
| Art. 17 | Right to erasure — backend-native by `subject_id` | backend | `PostgresBackend::erase_subject` (indexed delete) | `crates/themelio-storages/tests/compliance_erasure_postgres.rs` |
| Art. 30 | Records of processing — attribution | spine | `OriginSnapshot` frozen on `AuditRecord` (+ `OriginTrait::correlation_id`) | `crates/themelio-foundation/tests/compliance_origin.rs` |
| Art. 30 | Records of processing — first-entry hash | spine | `AuditEntry.prev_hash` initialised to zero | `crates/themelio-foundation/tests/compliance_audit_entry.rs` |
| Art. 30 | Records of processing — origin in tombstones | backend | `ErasableBackend::soft_delete` records the `origin` in the `Tombstone` | `crates/themelio-storages/tests/compliance_crudp_memory.rs` |
| Art. 32 | Security of processing — secret handling | spine | `Secret<T>` (redacted Debug, no implicit serde, zeroize on drop) | `crates/themelio-foundation/tests/compliance_secret.rs` |
| Art. 32 | Security of processing — password hashing | runtime | `Argon2Password` (Argon2id v19) | `crates/themelio-runtime/tests/compliance_argon2.rs` |
| Art. 32 | Authentication integrity — typed errors not panics | runtime | `Argon2Password::verify` returns `PasswordError` | `crates/themelio-runtime/tests/compliance_argon2.rs` |
| Art. 32 | Encryption-at-rest for `Pii<_, Sensitive>` | backend | AEAD value-column encryption-at-rest (XChaCha20Poly1305), opt-in via an injected key | `crates/themelio-storages/tests/compliance_encryption_postgres.rs` |

## DORA — Digital Operational Resilience Act (EU 2022/2554)

| Article | Requirement (summary) | Layer | Kit primitive | Test file |
|---|---|---|---|---|
| Art. 9 | Audit-trail retention — round-trip and reopen | runtime | `FileAuditLogger`, `verify_chain` | `crates/themelio-runtime/tests/compliance_file_logger.rs` |
| Art. 9 | Audit-trail retention — durability across restarts | runtime | `FileAuditLogger::open` re-verifies chain | `crates/themelio-runtime/tests/compliance_file_logger.rs` |
| Art. 9 | Authentication — password factor | runtime | `Argon2Password` (Argon2id v19) | `crates/themelio-runtime/tests/compliance_argon2.rs` |
| Art. 9 | Authentication — second factor (challenge/response) | runtime | `MfaMechanism`, `EmailCodeMechanism` (hashed codes, constant-time compare) | `crates/themelio-runtime/tests/compliance_mfa.rs` |
| Art. 9 | Challenge material never persisted in plaintext | runtime | `EmailCodeMechanism` stores only `H(code ‖ salt)` | `crates/themelio-runtime/tests/compliance_mfa.rs` |
| Art. 17 | Incident attribution — correlation propagation | spine | `CorrelationId`, `SpanId`, hex round-trip | `crates/themelio-foundation/tests/proptest_correlation.rs` |
| Art. 17 | Incident attribution — cross-service trace | runtime | W3C `traceparent` parser/formatter | `crates/themelio-runtime/tests/compliance_w3c.rs` |
| Art. 17 | Incident attribution — robustness to malicious input | runtime | W3C parser never panics | `crates/themelio-runtime/tests/proptest_w3c.rs` |
| Art. 17 | Incident timestamps — trusted, injectable clock | spine | `Clock`, `TrustedInstant`, `MockClock`, `SystemClock` | `crates/themelio-foundation/tests/compliance_time.rs` |
| Art. 17 | Origin kind in every dispatch | spine | `BaseOrigin<P>` variants (`System`/`Service`/`User`/`Anonymous`) | `crates/themelio-foundation/tests/compliance_origin.rs` |
| Art. 18 | Incident classification | spine | `IncidentClass`, `Severity` | `crates/themelio-foundation/tests/compliance_classification.rs` |
| Art. 19 | Major-incident reporting (24h clock) | spine/runtime | `ReportingDeadline` (window + `is_overdue`) + `Severity::Critical` threshold, recorded via the audit chain | `crates/themelio-runtime/tests/compliance_dora_incident.rs` |
| Art. 32 | Audit-log integrity — hash-chained entries | spine + runtime | `Hasher`-parametric chain (logic in `-foundation`, `FileAuditLogger` in `-audit`) | `crates/themelio-runtime/tests/compliance_file_logger.rs` |
| Art. 32 | Audit-log integrity — concurrent writers | runtime | Mutex-guarded append, chain holds | `crates/themelio-runtime/tests/compliance_file_logger.rs` |
| Art. 32 | Audit-log integrity — tamper detection (any position) | spine | `verify_chain` property | `crates/themelio-foundation/tests/proptest_chain.rs` |
| Art. 32 | Audit-log integrity — deterministic encoding | spine | `AuditEntry` serialises identically each call (BTreeMap fields) | `crates/themelio-foundation/tests/compliance_audit_entry.rs` |

## NIS2 — Network and Information Systems Directive 2 (EU 2022/2555)

| Article | Requirement (summary) | Layer | Kit primitive | Test file |
|---|---|---|---|---|
| Art. 3 | Essential / important entity classification | spine | `Nis2Class` | `crates/themelio-foundation/tests/compliance_classification.rs` |
| Art. 21 | Risk-management — event severity taxonomy | spine | `Severity` | `crates/themelio-foundation/tests/compliance_classification.rs` |
| Art. 21 | Risk-management — auditable trail | spine | `AuditLogger`, `AuditEntry` | `crates/themelio-foundation/tests/compliance_audit_entry.rs` |
| Art. 21(2)(j) | Multi-factor authentication where appropriate | runtime | `MfaMechanism`, `EmailCodeMechanism` | `crates/themelio-runtime/tests/compliance_mfa.rs` |
| Art. 21(2)(j) | MFA — code-length invariance | runtime | `EmailCodeMechanism` (4..=9 digits, proptest) | `crates/themelio-runtime/tests/proptest_mfa.rs` |
| Art. 23 | Incident notification — classification first | spine | `IncidentClass` ordering by severity | `crates/themelio-foundation/tests/compliance_classification.rs` |

## eIDAS 2.0 — Electronic ID, Authentication and Trust Services (Reg. 2024/1183)

| Article | Requirement (summary) | Layer | Kit primitive | Test file |
|---|---|---|---|---|
| Art. 24a | Identity binding on every operation | spine | `BaseOrigin::principal`, `BaseOrigin::User`/`Service` | `crates/themelio-foundation/tests/compliance_origin.rs` |

## PSD2 SCA — Strong Customer Authentication (Reg. (EU) 2018/389)

| Article | Requirement (summary) | Layer | Kit primitive | Test file |
|---|---|---|---|---|
| Art. 4(1)(a) | Knowledge + possession factor composed into one login flow | runtime | `themelio_auth::Auth` (orchestrates `verify_password` + `MfaMechanism`; emits `login_initiate`/`login_complete`) | `crates/themelio-runtime/tests/compliance_auth_flow.rs` |
| Art. 4(1)(b) | Possession factor (email-delivered code) | runtime | `EmailCodeMechanism` | `crates/themelio-runtime/tests/compliance_mfa.rs` |
| Art. 5 | Dynamic linking — challenge-specific salt | runtime | per-challenge salt mixed into the hash | `crates/themelio-runtime/tests/compliance_mfa.rs` |
| Art. 6 | Independence of factors — constant-time verify | runtime | `subtle::ConstantTimeEq` in `EmailCodeMechanism::verify` | `crates/themelio-runtime/tests/compliance_mfa.rs` |
| Art. 6 | Independence — unknown-email path constant-time | runtime | `Auth::login_initiate` constant-time warmup hash | `crates/themelio-runtime/tests/compliance_auth_flow.rs` |

## MiFID II — Markets in Financial Instruments Directive II (Dir. 2014/65/EU)

| Article / RTS | Requirement (summary) | Layer | Kit primitive | Test file |
|---|---|---|---|---|
| Art. 16(6) | Record-keeping of services & transactions — durable, retrievable, integrity-protected, attributable | runtime | WORM via the append-only `Hasher`-chained `FileAuditLogger` (reopen-verified) + `OriginSnapshot` | `crates/themelio-runtime/tests/compliance_mifid_records.rs` |
| RTS 25 (Reg. 2017/574) Art. 1–2 + Annex | Timestamp granularity (1 ms / 1 µs by activity) | runtime/spine | `TrustedInstant.wall_clock` granularity assertion | `crates/themelio-foundation/tests/compliance_time.rs` |
| RTS 25 Art. 2 + Annex — clock-divergence bound | Max divergence from UTC (1 s / 1 ms / 100 µs by gateway-to-gateway latency or activity) | spine | `Traceability::Synced { max_divergence }`; predicate over `AuditEntry` | `crates/themelio-foundation/tests/compliance_time.rs` |
| RTS 25 Art. 4 — traceability to UTC | Documented system of traceability of business clocks to UTC | spine | `Traceability::Synced { source, max_divergence }` self-reported on each reading | `crates/themelio-foundation/tests/compliance_time.rs` |
| Art. 25 | Appropriateness/suitability — assessment outcome recorded & attributable | runtime | audit + `OriginSnapshot` record the outcome; the assessment *logic* is product policy (Compass), not a spine primitive | `crates/themelio-runtime/tests/compliance_mifid_suitability.rs` |

> The mechanisms (WORM, chained audit, trusted time with a divergence bound,
> per-action attribution) are settled, and the article mappings are **confirmed**
> (RR-1 accepted, `docs/review-register.md`). Two settled points: the **divergence
> tier** is a per-product decision (100 µs is the HFT ceiling, not a universal
> target — the spine carries whatever bound the predicate asserts), and **RTS 25
> (Reg. (EU) 2017/574)** is the cited instrument — it is being repealed/transposed
> under the MiFIR review, so the citation will move to the successor RTS (RR-2),
> but the `Traceability` primitive does not change.

## ECSPR — EU Crowdfunding Service Providers Regulation (Reg. (EU) 2020/1503)

| Article | Requirement (summary) | Layer | Kit primitive | Test file |
|---|---|---|---|---|
| Art. 21 + Annex II | Entry knowledge test, simulation of ability to bear loss, risk-warning acknowledgement for non-sophisticated investors | runtime | `themelio_auth::Auth` gate + attributable, audit-logged acknowledgement (reuses PSD2/eIDAS auth primitives) | `crates/themelio-runtime/tests/compliance_ecspr_onboarding.rs` |
| Art. 22 | Precontractual reflection period — time-bounded withdrawal right | spine/runtime | `TrustedInstant`-stamped state transition; divergence-bounded deadline | `crates/themelio-runtime/tests/compliance_ecspr_reflection.rs` |
| Art. 23–24 + Annex I | Key Investment Information Sheet — kept updated, integrity/version-tracked | runtime/spine | `Hasher`-chained audit of KIIS versions (content is product data, not a spine type) | `crates/themelio-runtime/tests/compliance_ecspr_kiis.rs` |
| Art. 26 | Records of services & transactions — durable, attributable | runtime/spine | WORM + chained audit + `OriginSnapshot` | `crates/themelio-runtime/tests/compliance_ecspr_records.rs` |

> ECSPR reuses the same auth, audit, trusted-time, and classification
> primitives rather than introducing new ones — the intended demonstration of
> the "primitives profile over frameworks" rule. The article mappings are
> **confirmed** (RR-3 accepted, `docs/review-register.md`): the corrected numbers
> are 21 / 22 / 23–24 / 26 (earlier placeholder rows used incorrect numbers), no
> ECSPR-specific primitive is needed, and KIIS integrity rides the audit chain.

## ISO/IEC 27001 (Annex A controls touched)

| Control | Requirement (summary) | Layer | Kit primitive | Test file |
|---|---|---|---|---|
| A.5.34 | Privacy and PII protection | spine | `Pii<T, C>` | `crates/themelio-foundation/tests/compliance_pii.rs` |
| A.5.34 | PII protection — secret material | spine | `Secret<T>` | `crates/themelio-foundation/tests/compliance_secret.rs` |
| A.8.5 | Secure authentication information | runtime | `Argon2Password` | `crates/themelio-runtime/tests/compliance_argon2.rs` |
| A.8.15 | Logging — integrity of audit trail | spine + runtime | `Hasher`-chained `FileAuditLogger` | `crates/themelio-runtime/tests/compliance_file_logger.rs` |
| A.8.16 | Monitoring — propagating correlation | runtime | `TraceContext`, W3C propagation | `crates/themelio-runtime/tests/compliance_w3c.rs` |

## ENISA cryptographic guidelines

| Guideline area | Requirement (summary) | Layer | Kit primitive | Test file |
|---|---|---|---|---|
| Password hashing | Argon2id v19 with library defaults | runtime | `Argon2Password::new` | `crates/themelio-runtime/tests/compliance_argon2.rs` |
| MFA — code generation | OS-RNG numeric code, zero-padded | runtime | `EmailCodeMechanism::issue` (via `OsRng`) | `crates/themelio-runtime/tests/proptest_mfa.rs` |
| MFA — code storage | Only `H(code ‖ salt)` persisted; plaintext zeroized | runtime | `EmailCodeMechanism` + `Secret<T>` | `crates/themelio-runtime/tests/compliance_mfa.rs` |
| Sensitive-material handling | No accidental logging or serialisation | spine | `Secret<T>`: redacted `Debug` + zeroize-on-drop, with no `Display`/`Serialize` impl (compile-fail doctests) | `crates/themelio-foundation/tests/compliance_secret.rs` |
| Trace identifiers | 128-bit trace id, 64-bit span id, hex transport | spine | `CorrelationId`, `SpanId` hex round-trip | `crates/themelio-foundation/tests/proptest_correlation.rs` |

## Cross-consumer note (EOS)

Spine rows above are satisfied identically by the Synthonyx EOS kernel using
its own port adapters: EOS supplies a SHA-256 `Hasher`, an RTC/CLINT-backed
`Clock`, and a journal-backed `AuditLogger`, then re-uses the *same*
`AuditEntry`, `verify_chain`, `OriginSnapshot`, `Pii`/classification, and
`Severity`/`IncidentClass` types. EOS does **not** appear in this matrix (it is
a separate project with its own evidence chain), but the spine rows are the
contract both projects hold to. Runtime/backend/adapter rows are hosted-only
and have no EOS analogue.

## Adding a new compliance test

1. Author the test under `crates/<crate>/tests/compliance_<topic>.rs` (or
   `proptest_<topic>.rs`).
2. Add a row to the appropriate table with the **Layer** column filled in and
   the full repo-relative test path in backticks.
3. If the row touches MiFID II or ECSPR (or any not-yet-confirmed mapping),
   mark it `[assumed]` and add a corresponding entry to
   `docs/review-register.md`. The marker drops when the register entry closes.
4. Run `cargo test -p themelio-compliance-matrix-test`. It fails until the
   matrix and the on-disk test files agree.
