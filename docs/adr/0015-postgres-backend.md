# ADR 0015 — Postgres backend (async driver, clock-stamped, env-gated tests)

- Status: accepted
- Date: 2026-06-09

## Context

M5 needs a durable, production-grade `Backend` — you cannot run a real service
on the in-memory backend. `themelio-storage-postgres` is the first concrete
backend over a real database (PostgreSQL via `sqlx`). It is the **first library
crate with a hard `tokio` + `sqlx` dependency**, so this records how that stays
within the tier law and how its tests run.

## Decision

- **Async driver is sanctioned, confined.** The runtime tier is where async and
  heavy deps live (ADR 0001); the byte-CRUDP `Backend` trait stays
  executor-agnostic (`impl Future + Send`, no runtime dep). `sqlx::*`/`tokio`
  types may appear in **this crate's** API (it owns them — the canary excludes
  `themelio-storage-postgres`), but must not leak into any other crate.
- **Minimal `sqlx` features, no TLS in the kit.** Declare `sqlx` with
  `["runtime-tokio", "postgres"]` and **no TLS feature** — a TLS feature pulls
  `ring`, whose OpenSSL license is not on the `deny.toml` allow-list. TLS is the
  consuming application's choice (Cargo features union across the graph); the kit
  declares the minimal set so `cargo deny` stays green. Use the **runtime query
  API** (`sqlx::query`/`query_as`), not the compile-time `query!` macros, so the
  crate compiles with **no database and no `.sqlx` offline cache**.
- **Clock-stamped writes.** `PostgresBackend<C: Clock>` mirrors
  `MemoryBackend<C>` (ADR 0010): the caller provides a `PgPool` and a clock;
  `create`/`update` stamp a `written` instant so `apply_retention` can sweep by
  age. Live vs tombstoned mirrors the `MemoryBackend` `Entry` model (ADR 0009).
- **Idempotent schema.** The backend ensures a single key-value table (`CREATE
  TABLE IF NOT EXISTS`): `key BYTEA PRIMARY KEY, value BYTEA, written_nanos
  INT8, tombstoned BOOL, tombstone_origin TEXT`. Migrations beyond this are the
  product's concern.
- **Env-gated tests, CI Postgres service.** The compliance tests connect via
  `DATABASE_URL` and **skip when it is unset**, so local `cargo test`/preflight
  is green without a database; CI provides a Postgres service and runs them for
  real. The matrix rows are live (test files exist + referenced); CI proves them
  against Postgres.
- **Deferred to M5.2:** `erase_subject` (Art. 17 indexed delete) and
  encryption-at-rest (Art. 32, `Pii<_, Sensitive>`). Both need a design for
  carrying `subject_id` / sensitivity to the byte-opaque `Backend` (which today
  carries neither) plus a crypto dependency — their own ADR.

## Consequences

- `themelio-storage-postgres` depends on `themelio-storage` + `themelio-foundation`
  (spine) + `sqlx` + `tokio`. The spine and the base `Backend` trait are
  unchanged. `cargo deny` must confirm the sqlx tree pulls no OpenSSL-licensed
  `ring` (the no-TLS feature set).
- This increment flips the GDPR Art. 5(1)(e) CRUDP + retention rows live; the
  Art. 17 `erase_subject` and Art. 32 encryption rows stay `PLANNED` (M5.2).
- Add to `docs/adr/README.md`. No review-register entry (no regulatory mapping).
