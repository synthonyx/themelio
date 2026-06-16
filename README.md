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

### Spine (`no_std`, synchronous, dependency-free)

| Crate | Tier | Purpose |
|---|---|---|
| `themelio-foundation` | spine | The compliance vocabulary: `Get`, `Config`, `Origin`, `Event`, trusted time (`Clock`, `TrustedInstant`), `Secret`, `Pii`, `CorrelationId`, the `Hasher`-parametric audit-entry + chain logic, `AuditLogger`, `DispatchError`. |
| `themelio-compliance` | spine | EU regulatory taxonomy: `DataSubjectId`, classification, `IncidentClass`, `Nis2Class`, `Severity`, `Erasable`. |
| `themelio-primitives` | spine | `param!` / `env_param!` / `ConstU8..ConstBool` parameter sources and safe-math newtype helpers. |

### Hosted runtime (`std`, async)

| Crate | Tier | Purpose |
|---|---|---|
| `themelio` | facade | Re-exports the curated public API under feature flags. |
| `themelio-runtime` | runtime | `RuntimeBuilder<R>` composer + `Runtime<R>` registry; the async `Dispatch`/`DispatchAsync` traits; fans `Hooks` lifecycle across RTMs. |
| `themelio-storage` | runtime | Backend-agnostic async CRUDP storage traits with compliance hooks (encryption-at-rest, retention, erasure). |
| `themelio-audit` | runtime | Concrete audit sinks: `FileAuditLogger` (append-only, hash-chained, BLAKE3 default) and `TracingAuditLogger`. |
| `themelio-clock` | runtime | Hosted `SystemClock`: reads the OS clock and derives its `Traceability` divergence bound from the kernel NTP discipline (`adjtimex`). |
| `themelio-tracing` | runtime | `TraceContext` + a total W3C `traceparent` parser/formatter over the spine trace ids; executor-agnostic, with an opt-in `tokio` task-local carrier. |
| `themelio-password` | runtime | `Argon2Password` (Argon2id v19) over the spine `Secret<T>`; typed `PasswordError`, no panics. |
| `themelio-mfa` | runtime | `MfaMechanism` trait + `EmailCodeMechanism`: OS-RNG numeric code, salted `H(code‖salt)`, constant-time verify. |
| `themelio-auth` | runtime | `Auth`: composes password + MFA into a PSD2 SCA login flow; constant-time over unknown subjects; emits attributable `login_initiate`/`login_complete` records. |
| `themelio-storage-memory` | backend | In-memory CRUDP `Backend` — tests, cache-tier RTMs. |
| `themelio-storage-postgres` | backend | PostgreSQL `Backend` (`sqlx`): CRUDP, retention sweep, GDPR Art. 17 erasure by indexed `subject_id`. |
| `themelio-api-axum` | adapter | HTTP/JSON adapter — **no `axum::*` / `hyper::*` / `tower::*` types in the user-facing API**. |
| `themelio-sidecar` | adapter | Sidecar harness (HTTP/JSON over a Unix domain socket); also the module-isolation boundary (process/container, per ADR 0006). |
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
