# Architecture

A reading order for contributors landing in this codebase. Themelio is two
things wearing one name, and the single most important thing to understand
before reading any source is *which* of the two a given crate belongs to.

## The one-line summary

Themelio is **a shared compliance vocabulary (the spine) plus a hosted
application runtime built on top of it**. The spine is `no_std`, synchronous,
dependency-free, and dual-licensed Apache-2.0 / MIT so that *anything* can
depend on it — a web service, a CLI tool, a RISC-V kernel. The hosted runtime
adds async dispatch, storage backends, HTTP/sidecar edges, and the
machinery a network service needs. The thesis the whole project exists to
serve: a regulated system should be **compliant by construction from ring 0 to
the HTTP edge**, and the way you get there is by making every layer emit
evidence and carry attribution in *one* vocabulary.

## The two tiers, and why the split is load-bearing

The crate-level enumeration below reflects the five-crate layout of
[ADR 0025](adr/0025-consolidate-to-five-crates.md); the spine/runtime *split*
ADR 0001 established is unchanged, only the crate count.

```
   ┌──────────────────────────────────────────────────────────────────┐
   │  HOSTED RUNTIME TIER            std · async · tokio · http          │
   │  themelio-runtime (audit · clock · password · mfa · auth ·          │
   │      tracing modules, feature-gated)                                │
   │  themelio-storages (memory · postgres backends, feature-gated)      │
   │  themelio-apis (axum + future adapters, feature-gated)              │
   │  themelio (facade)                                                  │
   │                                                                     │
   │  Used by: web services, the OpenDesk-class app suite, distro        │
   │  tooling that needs a runtime, and (post network stack) OS          │
   │  userland apps.                                                     │
   └───────────────────────────────▲────────────────────────────────────┘
                                    │ depends on (inward only)
   ┌────────────────────────────────┴───────────────────────────────────┐
   │  SPINE TIER                     #![no_std] + alloc · sync · 0 deps    │
   │  themelio-foundation                                                 │
   │      (+ compliance · primitives modules, feature-gated)              │
   │                                                                      │
   │  The compliance vocabulary: identity/origin, classification, secret, │
   │  trusted time, audit-entry + hash-chain logic, severity/incident     │
   │  taxonomy, the Config seam, port-trait *definitions*.                │
   │                                                                      │
   │  Used by: EVERYTHING above, AND by external consumers including the  │
   │  Synthonyx EOS kernel (see "The EOS relationship").                  │
   └──────────────────────────────────────────────────────────────────┘
```

The regulatory taxonomy and numeric primitives are **features of
`themelio-foundation`** (`themelio_foundation::compliance` /
`::primitives`), default-off so a minimal consumer — the EOS kernel — pulls only
the core. `themelio-storages` and `themelio-apis` are plural *container* crates:
new backends and adapters arrive as features, not new crates.

The rule that makes this work, and that every review enforces:

- **The spine never imports the runtime tier**, and the spine never imports
  `std`, `tokio`, `http`, `axum`, `sqlx`, or any async runtime. It is
  `#![no_std]` + `alloc`, synchronous, `forbid(unsafe_code)`, and carries the
  strictest lint set in the workspace (safe-math `deny`, `missing_docs`).
- **The runtime tier is where async, I/O, and heavy dependencies live.** This
  is the only place `tokio`/`axum`/`sqlx` appear.
- **Adapter idioms never leak into user-facing API.** No `axum::*`,
  `sqlx::*`, `hyper::*`, `tower::*`, `tonic::*` types in any public signature
  outside the adapter crate that owns them. A CI canary grep enforces this.

Why bother: the spine is the part that has to run in environments that have no
allocator-of-last-resort, no threads, no `std::error::Error` (until you opt
in via `core::error::Error`), and no tokio. Keeping it pure is what lets the
same compliance types and trait shapes appear unchanged in a web service and
in a kernel. The moment `std` or `async` leaks downward, that promise breaks.

## The two target environments

The spine is designed against two environments. Knowing which one you are
serving tells you which tier you are allowed to touch.

| Environment | What it is | May depend on |
|---|---|---|
| **Hosted (`std`)** | Linux userspace: web services, the app suite, distro tooling, and OS userland apps once the OS has a `std` port + network stack. | Spine + hosted runtime. The full stack. |
| **Kernel (`no_std`)** | Ring-0 / S-mode code on RISC-V (Synthonyx EOS). No tokio, no `std`, sync only, `unsafe` quarantined to adapters. | Spine **only**. Provides its own port impls. |

The async RTM dispatch model (write one `async fn`, run it native or behind a
sidecar) is a **hosted-tier** feature. It does not, and should not, generalise
to the kernel — a kernel schedules its own work and speaks a synchronous
syscall ABI. Do not try to push the dispatch runtime down into the spine to
"share" it with the OS. The thing that is shared is the *vocabulary*, not the
runtime.

## The `Config` seam

The dependency-injection mechanism is unchanged from the previous design and
remains the heart of how an RTM stays environment-agnostic:

```rust
pub trait Config: 'static {
    const MODULE: &'static str;
    type RuntimeEvent: From<Self::Event>;
    type Event: themelio_foundation::Event;
    type Error: core::error::Error + Send + Sync + 'static + Into<DispatchError>;
    type Origin: OriginTrait;
    type Clock: Clock;          // was `Time: TimeSource`; see "Trusted time"
    type Audit: AuditLogger;
}
```

Each associated type is supplied by a runtime composer (hand-written today;
`compose_runtime!`-generated in a later phase). The trait *definition* lives
in the spine and is `no_std`. The *implementations* a hosted service wires in
(`SystemClock`, `FileAuditLogger`, `PostgresBackend`, …) live in the runtime
tier. A kernel supplies its *own* implementations of the same trait shapes
without ever touching the runtime tier. That symmetry is the whole point of
the seam.

## What changed from the previous (single-tier) design

If you worked on the pre-rebuild Themelio, four things moved:

1. **`themelio-foundation` is now the spine, not "the kernel of a web
   library".** It is `#![no_std]` + `alloc`, synchronous, and dependency-free.
   The async traits that used to live here moved up.
2. **`Dispatch`/`DispatchAsync` and the async `Backend` traits moved to the
   runtime tier.** The spine carries only synchronous trait definitions
   (`Clock`, `AuditLogger`, `Event`, `Get<T>`, the `Config` seam). Anything
   that can block on I/O is async and therefore hosted.
3. **The audit hash chain is hasher-parametric.** It used to hardcode BLAKE3.
   It is now generic over a `Hasher` port (ADR 0003), so a hosted service can
   pick BLAKE3 while a kernel picks SHA-256, sharing the *chain logic* without
   forking it. BLAKE3 remains the hosted default.
4. **Trusted time replaced bare timestamps** (ADR 0002). See below.

## Trusted time (ADR 0002)

The spine no longer hands out a bare `u64` timestamp. The time primitive is
`TrustedInstant`, and its load-bearing field is *how far the reading might be
from true UTC* — which is what MiFID II RTS 25 actually regulates, and what
both a kernel and a hosted service can honestly self-report.

```rust
/// Wall-clock time, nanoseconds since the Unix epoch (UTC). Newtype so there
/// is no bare arithmetic; i128 so there is no near-term overflow horizon.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WallClock(i128);   // safe-math methods only; no `impl Add`

/// The regulatorily load-bearing field: how far this reading might be from UTC.
pub enum Traceability {
    /// No synchronisation guarantee. The default you must explicitly beat.
    Unverified,
    /// Disciplined by `source`, estimated within `max_divergence` of true UTC.
    Synced { source: SyncSource, max_divergence: Duration },
}

pub enum SyncSource { Ntp, Ptp, Gnss, Hardware, Authority /* RFC 3161, later */ }

pub struct TrustedInstant {
    pub wall_clock: WallClock,
    pub monotonic: MonotonicNanos,   // session-relative; see caveat
    pub traceability: Traceability,
}

pub trait Clock { fn now(&self) -> TrustedInstant; }
```

How each environment satisfies the port:

- **Hosted `SystemClock`** reads wall-clock from the OS and reads its *own*
  error bound from `ntp_adjtime`'s `maxerror`, emitting
  `Synced { Ntp, … }` or `Unverified` if the clock is not disciplined.
- **EOS kernel adapter** derives wall-clock from the goldfish RTC and
  monotonic from CLINT `mtime`, stamping `Unverified` under QEMU and
  graduating to `Synced { Gnss/Ptp, … }` only on blessed hardware.
- **`MockClock`** returns whatever a test dictates, so divergence-checking
  logic is host-unit-testable.

When `TrustedInstant` is embedded in `AuditEntry`, every entry carries its own
trust level by construction; a compliance check becomes a predicate over the
chain ("every MiFID-reportable entry must carry `Synced { max_divergence <=
100µs }`"). Deferred to a later phase, documented now: a proper monotonic
*epoch* marker so cross-epoch comparison is a type error (for v1, monotonic is
session-relative and used only for intra-chain anomaly detection);
`SyncSource::Authority` (RFC 3161 cryptographic timestamping); and an explicit
note that nanos-since-epoch inherits Unix leap-second smearing.

## Exact decimal arithmetic (ADR 0019)

The spine likewise hands out no bare `f64` for a fractional quantity. The
numeric primitive is `themelio_foundation::primitives::Decimal<const SCALE: u32>`
(the `primitives` feature) — a signed
`i128` mantissa read as `mantissa × 10^(-SCALE)`: a bounded, fixed-scale,
base-ten-**exact** decimal (the COBOL `PIC 9(n)V9(m)` model). `f64` and binary
fixed-point are both decimal-*inexact* (`0.10` is unrepresentable), a
correctness-and-audit defect for the monetary amounts, thresholds, rates, and
ratios the v1 frameworks regulate.

```rust
pub struct Decimal<const SCALE: u32>(i128);   // safe-math only; no `impl Add`
```

The scale is **type-level**, so a scale mismatch on add/sub/compare is a compile
error and those operations are exact and lossless. Lossy operations (`mul_round`,
`div_round`, `rescale`) take an explicit output scale and a `RoundingMode` and
return `Result` — the two things a regulator asks of a calculation, its precision
and its rounding, are forced to the surface rather than buried in an operator.
Per the primitives-that-profile rule, `Decimal` is the foundational number and
`Money<SCALE>` (ADR 0020) is a profile built on top — a `Decimal<SCALE>` amount
tagged with a runtime ISO-4217 `Currency`, giving by-construction currency safety
(mixing currencies is a typed error, never a coercion) and exact allocation (a
split sums back to the original to the minor unit). It is also in the
`themelio-foundation` `primitives` module; currency stays a runtime field (transaction data is
denominated at runtime), and `SCALE` is the working precision, validated ≥ the
currency's minor units.

## Dispatch flow (hosted tier)

```
inbound request (HTTP / gRPC / sidecar IPC)
       │
       ▼
build an Origin (Origin::User { principal, correlation_id })
       │
       ▼
RTM call  ─────►  Dispatch::call(&self, origin)  ─────►  Result<Output, DispatchError>
                                │
                ┌───────────────┼──────────────────────────┐
                ▼               ▼                          ▼
          T::Clock::now()  T::Audit::record(...)    T::RuntimeEvent emitted
```

Every dispatch carries an `Origin` (who, plus a `CorrelationId`), returns
`Result<_, DispatchError>`, may append to the audit chain via `T::Audit`, may
emit `T::Event`, and reads time only through `T::Clock`. None of these touch
`std::time` or a global clock directly — the clippy `disallowed-methods` lint
enforces it.

## Compliance flow

```
Secret<T>                              Pii<T, C>
   │ Debug → redacted                     │ Debug → "Pii<category>(<redacted>)"
   │ Serialize → NOT IMPLEMENTED          │ transparent serde round-trip
   │ Drop → zeroize                       │ route on `C::CATEGORY`
   ▼                                       ▼
authentication path                  GDPR Art. 17 erasure (runtime tier)
   ▼                                  via `Erasable` fan-out / backend index
Argon2Password (Argon2id v19)
```

```
CorrelationId ──► TraceContext ──► W3C `traceparent` HTTP header (runtime tier)
   ▲                  │
   │                  ▼
OriginTrait::correlation_id()    task_local! (tokio)
   │
   ▼
AuditEntry.correlation_id ──► Hasher-chained entries (FileAuditLogger, BLAKE3 default)
```

The left/top halves (`Secret`, `Pii`, `Origin`, `CorrelationId`, the entry
type and chain *logic*) are spine. The right/bottom halves (W3C HTTP
propagation, the tokio task-local, the backend erasure fan-out, the concrete
file logger) are runtime tier.

## Lifecycle hooks (hosted tier)

RTMs may implement `Hooks` to plug into service lifecycle. Unchanged in shape;
all methods default to `Ok(())`.

```
on_boot      → once per process start, after Config is wired
on_idle      → periodic, between requests; deadline-bounded (retention sweeps)
on_migrate   → invoked by the migration orchestrator
on_shutdown  → once during graceful shutdown (LIFO across RTMs)
```

## Sidecar pattern and module isolation (hosted tier)

The same RTM, hosted in a separate process behind an API adapter, with the W3C
trace context propagating across the boundary. `SidecarServer<R>` /
`SidecarClient<R>` are runtime-tier transports.

This is also Themelio's **module-isolation** story. An early draft ran RTMs as
sandboxed `wasm32-wasip2` components in a `wasmtime` host; that WASM Component
Model tier is **rejected** (ADR 0006). Isolation is provided at deployment time
by a process/container boundary — the sidecar transport plus podman — which is a
stronger, more auditable guarantee than an in-process WASM sandbox and composes
with the sidecar Themelio builds anyway. Themelio's responsibility ends at the
sidecar transport abstraction; isolation beyond that is a deployment property of
how the operator runs the sidecars.

## The EOS relationship

Synthonyx EOS (the experimental compliance-native OS, crate prefix `seos-`) is
an **external consumer of the spine**, not a part of Themelio and not a
"systems-programming tier" inside Themelio. The relationship has three rules:

1. **Dependency points EOS → spine, never EOS → runtime tier.** The EOS kernel
   depends only on `themelio-foundation` (enabling the `compliance` feature for
   the regulatory taxonomy). It provides its own adapters that implement the
   spine port traits (`Clock`, `AuditLogger`, the `Hasher` it chains with,
   storage).
2. **EOS mechanism stays in EOS.** The object-model type-state lifecycle,
   `Capability<Unverified|Verified>`, the SOI ABI, measured boot, PMP fencing,
   the persistence engine — none of this moves into Themelio. It has exactly
   one consumer. What is shared is the *fact* a seal/authority-decision/erasure
   happened and its evidence shape, not the *mechanism* that produced it.
3. **Extraction is bidirectional.** Several primitives originated in EOS and
   become canonical in the spine: the trusted-time model (`TrustedInstant` +
   attestation), the hasher-as-a-port pattern, and the safe-math newtype
   discipline. Themelio's foundation is held to the *union* of both projects'
   strictest conventions because EOS imports it.

The independent convergence of `seos-domain`/`seos-core`/`seos-ports` and
`themelio-foundation` (with its `compliance` taxonomy) is the evidence that the
spine abstraction is real. The cost it avoids is maintaining the same compliance core twice.

## Regulatory scope and the "primitives that profile" rule

v1.0.0 targets eight EU frameworks: **GDPR, NIS2, DORA, eIDAS 2.0, PSD2 SCA,
ISO/IEC 27001, MiFID II, and the EU Crowdfunding Regulation (ECSPR, Reg.
2020/1503)**. They are implemented **gradually**, not at once; reaching v1.0.0
takes as long as it takes.

The design rule that keeps this tractable: build the spine taxonomy as
**primitives that the eight frameworks profile over**, not eight parallel
hierarchies. MiFID record-keeping and DORA incident evidence both ride the
audit chain + trusted time. PSD2 SCA and ECSPR investor-verification both ride
the same auth/MFA primitives. Classification serves GDPR and ISO 27001 alike.

**If you find yourself adding a framework-named type to the spine, stop** —
that is the signal you have left "primitive" and entered "policy", which
belongs in the consuming product, not the spine. The mapping from primitive to
framework obligation lives in `compliance.md`, which carries a per-layer
column precisely because one primitive satisfies different obligations in
different tiers.

## What lives where

Crate-prefixed paths name the absorbing crate of [ADR 0025](adr/0025-consolidate-to-five-crates.md);
where a concern is now a feature-gated module, the feature is named.

| Concern | Where | Tier |
|---|---|---|
| `Get<T>` parameter pattern | `-foundation::get` / `-foundation::primitives` (`primitives` feature) | spine |
| Per-RTM contract | `-foundation::config::Config` | spine |
| Caller identity | `-foundation::origin` (`OriginTrait`, `BaseOrigin<P>`) | spine |
| Trusted time | `-foundation::time` (`Clock`, `TrustedInstant`, `Traceability`) | spine |
| Correlation id (types) | `-foundation::correlation` | spine |
| Sensitive material | `-foundation::secret` (`Secret<T: Zeroize>`) | spine |
| Personal-data tagging | `-foundation::pii` (`Pii<T, C: PiiCategory>`) | spine |
| Audit entry + chain logic | `-foundation::audit` (entry types, `Hasher`-parametric chain, `AuditLogger` trait) | spine |
| Regulatory taxonomy | `-foundation::compliance` (`compliance` feature: `DataSubjectId`, classification, `IncidentClass`, `Nis2Class`, `Erasable`, …) | spine |
| Numeric primitives | `-foundation::primitives` (`primitives` feature: `Decimal`, `Money`) | spine |
| Errors | `-foundation::error::DispatchError` (`core::error::Error`) | spine |
| Dispatch entry point | `-runtime::dispatch` (`Dispatch`, `DispatchAsync`) | runtime |
| Async storage | `-storages` (CRUDP `Backend`, retention/erasure hooks) | runtime |
| Concrete audit sinks | `-runtime` `audit` feature (`FileAuditLogger`, `TracingAuditLogger`) | runtime |
| Hosted trusted clock | `-runtime` `clock` feature (`SystemClock`; `adjtimex`/`ntp_adjtime` → `Traceability`, RR-4) | runtime |
| W3C HTTP propagation | `-runtime` `tracing` feature | runtime |
| Password hashing | `-runtime` `password` feature (`Argon2Password`) | runtime |
| Backends | `-storages` `memory` / `postgres` features | runtime |
| HTTP / sidecar edges | `-apis` `axum` feature, `-sidecar` | runtime |
| Facade | `themelio` (feature-gated re-exports) | runtime |

## When in doubt

- **"Which tier does this go in?"** — if it can compile `#![no_std]` with no
  async and no heavy deps, it is a candidate for the spine. The instant it
  needs `tokio`, `http`, `sqlx`, or `std::error::Error`, it is runtime tier.
  If unsure, default to runtime tier; promoting later is cheaper than the
  `no_std` cut you would owe if you guessed wrong.
- **"Should this be in the spine just because it is pure?"** — purity is
  necessary but not sufficient. Ask: does a *second* consumer need it today? A
  pure type with one consumer (e.g. an EOS-only capability marker) stays with
  that consumer. Rule of three for the spine.
- **"Should this be async?"** — if it can block on I/O, yes, and therefore it
  is runtime tier. If it is pure computation, no.
- **"Can I reference a framework by name here?"** — in `compliance.md` and in
  the consuming product, yes. In a spine type name, no.
