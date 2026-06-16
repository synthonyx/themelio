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

Present today, as **five published crates** ([ADR 0025](../adr/0025-consolidate-to-five-crates.md):
two architectural boundaries — the `no_std` spine vs the runtime tier, and
isolating heavy optional deps — earn a crate split; features express "compile
only what you use" within them), plus the matrix gate. Heavy dependencies
(`blake3`, `libc`, `argon2`, `subtle`, `getrandom`, `tokio`, `sqlx`,
`chacha20poly1305`, `axum`, `serde_json`) are **opt-in features**; a default
build of each crate pulls none.

| Crate | Tier | What it holds |
|---|---|---|
| `themelio-foundation` | spine | The compliance vocabulary, plus the regulatory taxonomy and numeric primitives as **default-off feature modules**. Core (always-on) modules: `time` (`Clock`, `TrustedInstant`, `Traceability`, `MockClock`), `correlation` (`CorrelationId` + its 8-byte sibling `SpanId`, lowercase-hex `Display`/`FromStr` round-trip, typed `HexError`, total/safe-math; the W3C trace-id/parent-id transport form, ADR 0014), `origin` (`PrincipalId`, `OriginSnapshot`), `audit` (the `Hasher` port, `AuditRecord`/`AuditEntry<H>`, canonical encoding, `verify_chain`, the `AuditLogger` port), `secret` (the `Zeroize` *port* + safe impls, `Secret<T>` — redacted `Debug`, `expose_secret`, scrub-on-drop, never serde/`Display`; ADR 0007), `pii` (the mechanism-neutral `PiiCategory` trait + `Pii<T, C>`; ADR 0008), plus the `Config` seam and `DispatchError`. The **`compliance` feature** adds `themelio_foundation::compliance` — the regulatory taxonomy: classification (`Severity`/`IncidentClass`/`Nis2Class` — ordered, append-only, `non_exhaustive`), `DataSubjectId`, the `Erasable` trait (ADR 0008), the GDPR category markers `Personal`/`Pseudonymous`/`Sensitive` (impl the foundation `PiiCategory`), `RetentionPolicy` (ADR 0010), and `ReportingDeadline` (ADR 0017). The **`primitives` feature** adds `themelio_foundation::primitives` — the `Get<T>` parameter pattern + safe-math helpers, `Decimal<const SCALE: u32>` (ADR 0019, base-ten-exact fixed-point), and the `Money<const SCALE: u32>` currency-tagged profile (ADR 0020). Optional, default-off `serde` feature (transparent `Pii`/`Decimal`-as-string round-trips; `Secret` stays non-serde). With every feature off the crate is `no_std` + `forbid(unsafe_code)` + dependency-free. The compliance/primitives types are walked through in the guide's [compliance vocabulary](../guide/compliance-vocabulary.md) and [exact decimal](../guide/exact-decimal.md) chapters. |
| `themelio-runtime` | runtime | The runtime core (the `Config` seam realised as a runnable runtime, ADR 0005: `Module`, `DispatchAsync<Op>`, `Context<C>`, `RuntimeBuilder::new(...).build()`, `Runtime::call::<Op>`, defaulted `Hooks` lifecycle — **executor-agnostic**, no `tokio`, it only produces futures) plus **feature-gated modules**: `audit` (`Blake3` hosted-default `Hasher` + `FileAuditLogger`, append-only/BLAKE3-chained/fsync-per-append, re-verifies on `open`; pulls `blake3`); `clock` (`SystemClock` over the spine `Clock` port: `CLOCK_REALTIME`/`CLOCK_MONOTONIC` + `adjtimex` NTP-discipline `Traceability` bound, RR-4, Linux-only, guarded `unsafe` FFI over `libc`); `password` (`Argon2Password`, Argon2id v19, constant-time `verify`, typed `PasswordError`, no panics — ADR 0011; pulls `argon2`); `mfa` (`MfaMechanism` trait + `EmailCodeMechanism`: OS-RNG numeric code, salted `H(code‖salt)`, constant-time `subtle` verify — ADR 0012; pulls `subtle`/`getrandom`); `auth` (the PSD2 SCA login flow `Auth<M>` composing password + MFA, library-mediated/stateless/two-call, constant-time over unknown subjects, typed `AuthError` — ADR 0013); `tracing` (`TraceContext` + a total W3C `traceparent` parser/formatter over the spine trace ids, executor-agnostic, with an opt-in `tracing-tokio` feature adding a `task_local!` carrier — ADR 0014). Module dependencies stay confined to their feature. |
| `themelio-storages` | runtime | The async CRUDP `Backend` trait (create/read/update/delete/paginate over byte keys + values; `Page`) and its compliance hooks — opt-in `ErasableBackend` (soft-delete/purge/tombstone, GDPR Art. 5/17/30, ADR 0009) and `RetentionBackend` (`apply_retention(now, policy)`, retention-by-age, ADR 0010) — **executor-agnostic**, no `tokio`. Backends are **features**: `memory` (default; `MemoryBackend<C: Clock = NoClock>`, a `BTreeMap` behind a mutex, implements `ErasableBackend` + `RetentionBackend`, clock-injected write-stamping for age sweeps) and `postgres` (`PostgresBackend<C: Clock>`, the first **durable** backend over `sqlx`/`tokio` — CRUDP + `ErasableBackend` + `RetentionBackend`, `ensure_schema()`, backend-native subject erasure `erase_subject(&DataSubjectId)` for GDPR Art. 17 and AEAD encryption-at-rest `with_encryption(...)` for Art. 32 via `chacha20poly1305`, **no TLS**, runtime query API so it builds with no DB; ADR 0015/0016). A plural *container* crate: new backends (sqlite, …) arrive as features, not new crates. The `postgres` feature is the runtime tier's hard `sqlx`+`tokio` home; `sqlx::*`/`tokio` types appear only in this crate (the canary excludes `themelio-storages/`). Postgres compliance tests are **env-gated on `DATABASE_URL`**. Walked through in the guide's [persistence](../guide/persistence.md) chapter. |
| `themelio-apis` | runtime | HTTP/JSON (and future) edges. The **`axum` feature** exposes a `Runtime<M>` over HTTP/JSON: `Api::new(Arc<Runtime<M>>, origin_extractor)` + `.route::<Op>(method, path)` + `.into_router() -> axum::Router` (the consumer serves it on its own tokio). The adapter owns JSON ↔ `Op`/`Output`, origin extraction, the inbound-`traceparent` edge, and `DispatchError` → HTTP status; ops opt into serde **per route**, so the runtime + spine stay serde-free. **The axum owner** — the architectural law forbids `axum::*`/`hyper::*`/`tower::*` only *outside* the owning crate, so returning an `axum::Router` here is correct (the canary excludes `themelio-apis/`); pulls `axum`/`serde`/`serde_json`/`getrandom`. **No TLS feature**, **no `tokio` feature** (the consumer serves the `Router`). A plural *container* crate: new adapters (sidecar, …) arrive as features. No compliance-matrix row — transport, not a primitive. ADR 0018. Walked through in the guide's [wiring an adapter](../guide/wiring-an-adapter.md) chapter. |
| `themelio` | facade | Feature-gated re-exports; consumers depend on this or on member crates directly. The consumer-facing feature names are **unchanged** (`compliance`, `primitives`, `audit`, `clock`, `password`, `mfa`, `auth`, `tracing`, `runtime`, `storage`, `storage-memory`, `storage-postgres`, `api-axum`); each now forwards to a feature on one of the four crates above (so existing consumer code and the examples are unaffected — ADR 0025). |
| `themelio-compliance-matrix-test` | tooling | Workspace-only (`publish = false`): the matrix gate. Asserts every live test reference in `docs/compliance.md` exists on disk and every on-disk `compliance_*.rs`/`proptest_*.rs` is referenced live. Wired into CI. |

Planned, as **features** of the existing crates (not new crates — ADR 0025):
the remaining API edge, a `sidecar` adapter feature on `themelio-apis`, alongside
the `axum` adapter that is now present. The runtime modules are complete
(`audit`/`clock`/`password`/`mfa`/`auth`/`tracing`), as are the `memory` and
`postgres` backends. Two frameworks need **no module of their own** — both are
cross-feature *reuse demonstrations* of existing primitives, not parallel
hierarchies. **ECSPR** (EU Crowdfunding Reg. 2020/1503): onboarding under the
`auth` feature (Art. 21), reflection-deadline in `themelio-runtime` (Art. 22,
over `TrustedInstant`), and KIIS version history + WORM records under the `audit`
feature (Art. 23–24/26, the hash-chained audit log) — all test-only, their
mappings confirmed (RR-3 accepted 2026-06-09, `[assumed]` markers dropped).
**DORA Art. 19** major-incident reporting follows the same precedent: no
dedicated crate or module, just the spine `ReportingDeadline` primitive + the
ordered `Severity` + the audit chain, proven test-only under the `audit` feature
(ADR 0017). (The WASM Component Model tier was rejected and removed — ADR 0006;
module isolation is a deployment concern via the sidecar + container boundary.)
See `docs/architecture.md`'s "what lives where" table for the authoritative tier
assignment of each.

**Where `tokio`/`sqlx`/`axum` enter.** `themelio-runtime`'s core and
`themelio-storages`' base `Backend` trait are deliberately executor-agnostic:
they only *produce* `impl Future + Send` and take no async-runtime dependency, so
they stay portable (the ADR 0005 rule). A hard `tokio` + `sqlx` dependency is
sanctioned only where a crate genuinely drives I/O against a real async driver:
the service *edge* (the example binary) and the durable backend behind
`themelio-storages`' **`postgres` feature**, which talks to PostgreSQL over
`sqlx` (ADR 0015). `axum` enters only behind `themelio-apis`' **`axum` feature**
— a deliberate exception in the other direction: it takes **no** `tokio` feature,
because it only *produces* an `axum::Router` and lets the consumer's own tokio
serve it (ADR 0018) — the same producer-not-driver posture as the executor-
agnostic surfaces above it. In every case the heavy dep is confined to the
feature that needs it (a default build of each crate pulls none), and the
adapter idioms (`sqlx::*`/`axum::*`) appear only in the owning crate (the canary
excludes `themelio-storages/` and `themelio-apis/`).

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
