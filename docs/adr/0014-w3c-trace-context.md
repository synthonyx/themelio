# ADR 0014 — W3C trace context

- Status: accepted
- Date: 2026-06-09

## Context

DORA Art. 17 (incident attribution across services) and ISO 27001 A.8.16
(monitoring — propagating correlation) need a distributed-tracing identifier
that crosses service boundaries. The de-facto wire format is the W3C Trace
Context `traceparent` header. The spine already has `CorrelationId` (a 16-byte
trace id carried in every `AuditRecord`); what is missing is its `SpanId`
sibling, a hex transport form, and the W3C binding.

## Decision

Split across the two tiers, following where the matrix already maps each piece.

- **Spine (`themelio-foundation`):** add `SpanId` ([u8; 8], the W3C parent/span
  id width) alongside `CorrelationId`, and a lowercase-hex round-trip
  (`Display` + `FromStr`) for **both**. These are mechanism-neutral trace
  identifiers, not framework-named types — they belong with `CorrelationId`.
  Parse failures are a typed `HexError` (`core::error::Error`); parsing never
  panics, and uses safe math (`chunks_exact(2)` + `u8::from_str_radix`, no bare
  index/`*`/`+`). The existing byte API and the `AuditRecord` canonical encoding
  are unchanged — the hex is purely additive.
- **Runtime (`themelio-tracing`):** `TraceContext { trace_id, span_id, sampled }`
  and the W3C `traceparent` `00-<32hex>-<16hex>-<2hex>` parser/formatter, built
  over the spine hex. The parser is **total** (typed `TraceParentError`, never
  panics) and rejects malformed input — wrong shape, unsupported version, bad
  hex, or the W3C-invalid all-zero ids.
- **Executor-agnostic by default; tokio task-local behind an opt-in feature.**
  The default crate (parse/format + `TraceContext`) takes no async-runtime
  dependency and satisfies every matrix row — keeping the library tier
  executor-agnostic, with `tokio` only at the edge. An optional `tokio` feature
  adds a `task_local!` current-context carrier for in-process propagation.

## Consequences

- `SpanId` joins the spine on `CorrelationId`'s precedent; the trace-id/span-id
  hex-round-trip spine rows go live (`proptest_correlation.rs`). A `SpanId`
  consumer beyond tracing is expected (the HTTP adapter, EOS), so it earns its
  spine home rather than being rebuilt later.
- `themelio-tracing`'s default build has no `tokio`; the `tokio` feature opts
  into the task-local. The crate is gated behind the facade `tracing` feature.
- The HTTP adapter (`themelio-api-axum`, M5) maps `TraceContext` to/from the
  `traceparent` header at the edge.
- Add to `docs/adr/README.md`. No review-register entry (confident mappings).
