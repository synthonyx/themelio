# Themelio

Compliance-by-construction infrastructure for Rust, focused on EU-regulated
software. Themelio is two tiers under one name:

- **Spine** — a `no_std`, synchronous, dependency-free *compliance vocabulary*:
  identity/origin, classification, secrets, trusted time, audit-chain logic,
  and the `Config` seam. Anything can depend on it — a web service, a CLI, a
  RISC-V kernel.
- **Hosted runtime** — async dispatch, storage backends, HTTP/sidecar
  edges: the machinery a network service needs, built on the spine.

The thesis the whole project serves: a regulated system should be **compliant
by construction from ring 0 to the HTTP edge**, with every layer emitting
evidence and carrying attribution in one vocabulary. Themelio targets **GDPR,
NIS2, DORA, eIDAS 2.0, PSD2 SCA, ISO/IEC 27001, MiFID II, and the EU
Crowdfunding Regulation (ECSPR)** — implemented gradually toward a
production-ready v1.0.0.

Compliance primitives — tamper-evident audit chain, secret redaction, PII type
tagging, trusted-time injection, W3C trace propagation — are part of the spine,
so they cannot be retrofitted.

See [`docs/architecture.md`](docs/architecture.md) for the mental model and
[`docs/compliance.md`](docs/compliance.md) for the regulation → primitive →
layer → test matrix. Building a product *on* Themelio (EOS, Synthonyx Linux,
Compass, Sovereign)? Start with
[`docs/consuming-themelio.md`](docs/consuming-themelio.md) — per-project
guidance on which tier to depend on and what to watch for.

## License

Dual-licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option, per common Rust-ecosystem practice. The permissive license is
deliberate: it lets the spine be consumed by the GPL-3.0 Synthonyx EOS kernel,
by AGPL/proprietary products, and by third parties without friction. Unless you
state otherwise, any contribution you intentionally submit for inclusion is
dual-licensed as above, without additional terms.

## Crates

Five published crates, plus an internal test gate. Two architectural
boundaries earn a crate split — the `no_std` spine versus the `std`/async
runtime tier, and isolating heavy optional dependencies — and features express
"compile only what you use" within them. Heavy dependencies (`blake3`, `libc`,
`argon2`, `subtle`, `getrandom`, `tokio`, `sqlx`, `chacha20poly1305`, `axum`,
`serde_json`) are **opt-in features**: a default build of each crate pulls
none. The full rationale is [ADR 0025](docs/adr/0025-consolidate-to-five-crates.md).

### Spine (`no_std`, synchronous, dependency-free by default)

| Crate | Tier | Purpose |
|---|---|---|
| `themelio-foundation` | spine | The compliance vocabulary: `Get`, `Config`, `Origin`, `Event`, trusted time (`Clock`, `TrustedInstant`), `Secret`, `Pii`, `CorrelationId`, the `Hasher`-parametric audit-entry + chain logic, `AuditLogger`, `DispatchError`. The EU regulatory taxonomy (`DataSubjectId`, classification, `IncidentClass`, `Nis2Class`, `Severity`, `Erasable`) lives behind the `compliance` feature at `themelio_foundation::compliance`; the numeric primitives (`Decimal`, `Money`, the `Get<T>` parameter sources and safe-math helpers) behind the `primitives` feature at `themelio_foundation::primitives`. With every feature off it is `no_std` + `forbid(unsafe_code)` + dependency-free. |

### Hosted runtime (`std`, async)

| Crate | Tier | Purpose |
|---|---|---|
| `themelio-runtime` | runtime | Runtime core (`RuntimeBuilder<R>` composer + `Runtime<R>` registry, the async `Dispatch`/`DispatchAsync` traits, the `Hooks` lifecycle) plus feature-gated modules: `audit` (`FileAuditLogger`/`Blake3`, BLAKE3 default), `clock` (`SystemClock`, `adjtimex` divergence bound), `password` (`Argon2Password`), `mfa` (`MfaMechanism` + `EmailCodeMechanism`), `auth` (PSD2 SCA login flow), and `tracing` (`TraceContext` + W3C `traceparent`, with an opt-in `tracing-tokio` task-local carrier). |
| `themelio-storages` | runtime | The async CRUDP `Backend` trait + compliance hooks (retention, erasure, encryption-at-rest), with backends as features: `memory` (default; in-memory `Backend` for tests and cache-tier modules) and `postgres` (PostgreSQL via `sqlx`: CRUDP, retention sweep, GDPR Art. 17 erasure by indexed `subject_id`). A plural *container* crate — new backends are added as features, not new crates. |
| `themelio-apis` | runtime | HTTP/JSON (and future) edges. The axum adapter is behind the `axum` feature — **no `axum::*` / `hyper::*` / `tower::*` types in the user-facing API**. A plural *container* crate — new adapters are added as features. |
| `themelio` | facade | Re-exports the curated public API under feature flags (`compliance`, `primitives`, `audit`, `clock`, `password`, `mfa`, `auth`, `tracing`, `runtime`, `storage`, `storage-memory`, `storage-postgres`, `api-axum`); each forwards to a feature on one of the four crates above. |
| `themelio-compliance-matrix-test` | — | Internal test crate that enforces `docs/compliance.md`; never published. |

## What you don't type

The adapters hide their dependencies. Composing a service, you never write
`axum::Router`, `sqlx::PgPool`, `hyper::Server`, or `tokio::net::TcpListener` —
each is behind a Themelio-defined wrapper, and a CI canary enforces that no
adapter idiom leaks into a user-facing signature.

## The EOS relationship

The Synthonyx EOS kernel (a separate `no_std` RISC-V OS) consumes the **spine
only**, providing its own port impls (a SHA-256 `Hasher`, an RTC/CLINT `Clock`,
a journal `AuditLogger`) and reusing the same `AuditEntry`, classification, and
attribution types. EOS mechanism never lives here; Themelio shares its
*vocabulary* with EOS, never its *runtime*. See `docs/architecture.md`.

## Status

Pre-production (`0.x`). The public API may break on minor bumps until `1.0.0`,
which is reserved for the multi-dimensional production-ready state. The rebuild
starts from the spine and grows outward; the compliance matrix grows row-by-row
as primitives and their tests land.
