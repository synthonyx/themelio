# ADR 0018 — HTTP adapter shape (typed dispatch router)

- Status: accepted
- Date: 2026-06-09

## Context

`themelio-api-axum` is the first adapter: it exposes a `Runtime<M>` over
HTTP/JSON. The runtime's dispatch is operation-keyed and generic —
`Runtime::call::<Op>(&origin, op) -> Result<Output, DispatchError>` with **no
serde bound** at the runtime layer (ADR 0005 deliberately rejected a single
request enum). So the adapter must decide how HTTP maps to typed dispatch, and
how it does so without leaking adapter idioms into any other crate (the canary
grep excludes this crate; no other crate may name `axum::*`/`hyper::*`/`tower::*`).

## Decision

- **A typed dispatch router builder.** `Api::new(Arc<Runtime<M>>, origin_extractor)`
  then `.route::<Op>(method, path)` per operation, then `.into_router()`. Per
  route the adapter owns: JSON body → `Op`, `runtime.call`, `Output` → JSON,
  origin extraction, the `traceparent` edge, and `DispatchError` → HTTP status.
- **`axum::Router` is the owned public output.** The rule forbids `axum::*` only
  *outside* the owning adapter crate; this crate owns the idiom, so returning a
  `Router` is correct (it is what an axum adapter is for). Like the `sqlx`
  coupling in `themelio-storage-postgres` (ADR 0015), the adapter's API tracks
  `axum`'s version — a documented, accepted coupling, confined to this crate.
- **Module ops opt into serde.** `route::<Op>` adds `Op: DeserializeOwned` +
  `Output: Serialize` — bounds the adapter imposes per route; the runtime and
  spine stay serde-free. A module exposed over HTTP derives serde on its ops.
- **Origin via a pluggable extractor** `Fn(&HeaderMap) -> Result<Origin,
  DispatchError>`, so auth/identity is the consumer's policy and an extraction
  failure reuses the existing error mapping (`Unauthorized` → 401) — no new error
  type. A helper `anonymous_origin` builds `BaseOrigin::Anonymous`, taking the
  correlation from the inbound `traceparent`'s `trace_id` (unifying the W3C trace
  with the audit correlation), or a freshly generated `CorrelationId`
  (`getrandom`, the kit's concrete-RNG pattern) when absent.
- **`DispatchError` → status:** `Unauthorized` → 401, `Invalid{message}` → 400
  (with the message — it is client-facing validation), `UnknownModule` → 404,
  `Module{module,..}` → 500 (module name only — the source is not echoed, to
  avoid leaking internals). JSON error bodies.
- **Minimal trace edge:** parse the inbound `traceparent` best-effort, seed the
  correlation, echo it on the response; per-request span minting is deferred.
- **No TLS feature** on `axum` (TLS pulls `ring`/OpenSSL — off the deny
  allow-list; TLS is the consuming app's concern), and no `tokio` feature (the
  consumer serves the `Router`). **No new compliance-matrix row** — the adapter
  is transport, not a regulatory primitive. Add to `docs/adr/README.md`.

## Consequences

- `themelio-api-axum` depends on `themelio-runtime` + `themelio-foundation` +
  `themelio-tracing` (inward) + `axum`/`serde`/`serde_json`/`getrandom`. The
  spine, `themelio-runtime`, and the canary are unaffected (axum stays in this
  crate). `cargo deny` must confirm the axum tree pulls no `ring`/OpenSSL.
- The single-module-per-runtime shape matches ADR 0005's current state;
  multi-module composition over one router is a later refinement.
