# Trace context

When an incident touches three services, the question a regulator asks is not
"what broke" but "show me, end to end, everything that happened to *this*
request". DORA Art. 17 calls that incident attribution across services; you
cannot answer it unless every service stamps its work with the same identifier
and that identifier survives the hop between them.

This chapter pairs with [The audit chain](audit-chain.md): there you saw the
trace id sitting inside every `AuditRecord` as the evidence trail; here you see
it as a value with a transport form, and how it crosses a service boundary as a
W3C `traceparent`. The mapping from these primitives to the obligations they
satisfy (DORA Art. 17, ISO 27001 A.8.16, ENISA trace identifiers) lives in
[`../compliance.md`](../compliance.md) — this chapter teaches the idiom, not the
matrix.

## Two ids: the trace and the span

Distributed tracing names two things. The **trace id** identifies one logical
request as it fans out across services; the **span id** names one operation
*within* that trace. Themelio's spine carries both as mechanism-neutral values,
sized to the W3C Trace Context widths so an HTTP edge can map them without loss:

```rust
use themelio_foundation::correlation::{CorrelationId, SpanId};

let trace = CorrelationId::from_bytes([0x4b; 16]); // 128-bit trace id
let span  = SpanId::from_bytes([0x1a; 8]);         // 64-bit span id
```

`CorrelationId` is the same 16-byte id you already met in the audit chain — the
one tying together everything done while handling one request, with
`CorrelationId::NIL` (all-zero) meaning "no correlation". `SpanId` is its
8-byte sibling. Both are opaque values: how they are *generated* is a runtime-tier
concern (an RNG port), and the spine never ascribes meaning to their bytes.

Each has a lowercase-hex transport form via `Display` and `FromStr` — 32 hex
digits for a trace id, 16 for a span id — so an id can travel as text and come
back as the same value:

```rust
use core::str::FromStr;

let text = trace.to_string();                       // "4b4b…4b" (32 digits)
let back  = CorrelationId::from_str(&text)?;
assert_eq!(trace, back);
```

Parsing is **total**: malformed input is a typed `HexError` (`Length` or
`Digit`), never a panic, and the parser uses safe math throughout. The byte API
(`from_bytes` / `to_bytes`) is unchanged and remains what the audit chain's
canonical encoding uses — the hex form is purely additive transport.

## How the trace id is already your evidence trail

You do not have to wire anything to get attribution into your evidence. The
trace id is carried in every `AuditRecord` (`record.correlation_id`), so a
verified audit chain is *already* an attribution trail: filter the chain by
`correlation_id` and you have every audited action taken on one request, each
entry carrying its own `TrustedInstant` and frozen `OriginSnapshot`. That is the
DORA Art. 17 evidence — the chain you built in the audit-chain chapter, read
through the lens of one request. The trace context adds the missing half: making
that same id cross the wire to the *next* service.

## The W3C `traceparent`

Across a service boundary, the de-facto wire format is the W3C Trace Context
`traceparent` header: `00-<32 hex trace-id>-<16 hex span-id>-<2 hex flags>`. The
runtime-tier `tracing` module of `themelio-runtime` provides the value that
carries those three fields and the total parser/formatter for the header form:

```rust
use core::str::FromStr;
use themelio_runtime::tracing::TraceContext;

let cx = TraceContext::new(trace, span, /* sampled */ true);
let header = cx.to_string();          // "00-4b…4b-1a…1a-01"

let parsed = TraceContext::from_str("00-4b…4b-1a…1a-01")?;
assert_eq!(parsed.trace_id(), trace);
assert!(parsed.sampled());
```

The parser is **total** — every malformed input is a typed `TraceParentError`,
never a panic, which is the property you want when the bytes arrive from an
untrusted peer over the network. It rejects the wrong shape (`Format`), an
unsupported version (`Version` — only `00` is accepted), bad hex in either id
(`TraceId` / `SpanId`), bad flags (`Flags`), and — following the W3C spec — the
all-zero trace and span ids, which are reserved as invalid. The decisions behind
the spine/runtime split and the total parser are recorded in
[ADR 0014](../adr/0014-w3c-trace-context.md).

## Executor-agnostic, with an opt-in tokio carrier

Like the rest of the runtime core, the `tracing` module takes **no async-runtime
dependency by default**. Parsing, formatting, and `TraceContext` are plain
synchronous values that satisfy every compliance row on their own, so the module
stays portable across executors.

In-process propagation — making "the current trace context" available deep in a
call stack without threading it through every signature — is opt-in behind the
`tracing-tokio` feature, which adds a task-local carrier:

```rust
// with features = ["tracing-tokio"]
use themelio_runtime::tracing::{current, scope, TraceContext};

scope(cx, async {
    // anywhere inside this future:
    let here = current();   // Option<TraceContext>
}).await;
```

`scope` runs a future with `cx` set as the current context; `current` reads it
back, returning `None` when no context is in scope. Reach for the feature only
when you want in-process propagation; the parse/format core needs none of it.

## Where the HTTP binding lives

Notice that nothing above touched an HTTP header type — `TraceContext` parses and
formats a *string*, and stops there. Reading a `traceparent` header off an
inbound request and writing one onto an outbound call is the API adapter's job,
landing with `themelio-apis`' `axum` feature in M5. That is deliberate: the adapter idiom
(`http::HeaderMap` and friends) must never leak into a user-facing signature, so
the spine and the `tracing` module speak only in values and strings, and the edge
crate owns the header binding. When that chapter lands you will see the
round-trip end to end; until then, `TraceContext` is the seam you build to.
