# Wiring an adapter: exposing a runtime over HTTP

[Composing a service](composing-a-service.md) left a `Runtime` you can `call`
in-process — `runtime.call(&origin, op).await` dispatches a typed operation to a
module and gives you back a typed output. That is the whole runtime: a function
from an origin and an operation to a result. What it deliberately does *not* do
is speak HTTP. It has no idea what a header is, no serde bound, no notion of a
status code. That is correct — the runtime is mechanism, and an HTTP edge is one
particular transport over it.

This chapter wires that edge. `themelio-apis`' `axum` feature is Themelio's first
adapter: it turns a `Runtime<M>` into an `axum::Router` you serve with your own
tokio. The
worked example is a tiny `Echo` module — one operation, `Say`, that returns what
you sent it — kept small on purpose so the wiring, not the domain logic, is what
you read. Everything here applies unchanged to the `Ledger` of the previous
chapter; `Echo` just gets out of the way.

The shape of the adapter, and the one rule that governs it, are recorded in
[ADR 0018](../adr/0018-http-adapter-shape.md). The rule first, because it is the
reason the chapter exists.

## Why an adapter exists at all

The architectural law says adapter idioms never leak into user-facing API: no
`axum::*`, `hyper::*`, or `tower::*` type may appear in any crate's public
signature — the canary grep enforces zero hits. A runtime that returned an
`axum::Router`, or a module whose operation took an `http::HeaderMap`, would
braid the framework into the spine, and the next time axum had a breaking
release the whole library would move with it.

So the coupling is *quarantined to one crate*. `themelio-apis` is allowed to
name axum types — indeed it returns an `axum::Router`, because producing a
router is precisely what an axum adapter is *for*. The rule forbids the idiom
everywhere **except** the crate that owns it. This is the same bargain
`themelio-storages`' [`postgres` backend](persistence.md) strikes with `sqlx` (ADR 0015): a
documented, accepted, single-crate coupling whose version you track on purpose,
in exchange for the rest of the library staying transport-agnostic. The runtime
and the spine never learn that HTTP exists.

## The Api builder

You build the edge the same way you dispatch: per operation, typed. `Api::new`
takes the runtime (shared, since the router holds it across requests) and an
*origin extractor* — a function that turns inbound headers into an `Origin`.
Then you add one route per operation and ask for the router:

```rust
use std::sync::Arc;
use themelio_apis::{Api, anonymous_origin};
use axum::http::Method;

let api = Api::new(Arc::new(runtime), anonymous_origin)
    .route::<Say>(Method::POST, "/echo")
    .into_router();
```

`route::<Op>(method, path)` registers one operation at one HTTP method and path.
Behind that single line the adapter owns the entire request lifecycle for that
route: read the JSON body into an `Op`, extract the origin from the headers, seed
the trace correlation, call `runtime.call`, serialise the `Output` back to JSON,
and map any `DispatchError` to a status code. `into_router()` hands you the
finished `axum::Router`. Nothing in your module changed to make this work — the
adapter wraps the runtime from the outside.

This matches the runtime's current single-module-per-runtime shape (ADR 0005):
each route exposes one of *that* module's operations. Routing several modules
under one router is a later refinement.

## Operations opt into serde

The runtime is serde-free by design — ADR 0005 deliberately rejected a single
request enum, so `Runtime::call` carries no serialization bound at all. The
adapter is where serde enters, and it asks for it *per route*: `route::<Op>`
requires `Op: DeserializeOwned` and `Output: Serialize`. Those bounds live on the
adapter method, not on the runtime, so a module that is never exposed over HTTP
never grows a serde dependency.

A module you *do* want to reach over HTTP derives serde on the operation and its
output:

```rust
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct Say {
    pub message: String,
}

#[derive(Serialize)]
pub struct Echoed {
    pub message: String,
    pub at: String,   // the TrustedInstant, rendered for the wire
}
```

That is the only contact your domain types have with the wire. The request body
deserialises into `Say`, the runtime dispatches it, and the `Echoed` it returns
serialises into the response body. The spine and the runtime stay exactly as
serde-free as they were; the opt-in is local to the operations you publish.

## The origin extractor

Every dispatch needs an `Origin` — *who* is making this call — and the adapter
gets one from a pluggable extractor with the signature

```rust
Fn(&HeaderMap) -> Result<Origin, DispatchError>
```

This is the seam where authentication and identity live, and it is the
*consumer's* policy, not the adapter's. Your extractor reads whatever your
deployment authenticates with — a bearer token, an mTLS subject, a gateway
header — and produces the `Origin` the module will attribute its audit entries
to. Because identity is policy, the adapter ships none: it gives you the hook and
the error mapping.

The error mapping is the elegant part. An extractor that cannot authenticate the
caller returns `DispatchError::Unauthorized`, and that reuses the *existing*
error path — there is no new auth-error type and no special case. An auth failure
becomes a 401 by the same table that maps every other dispatch error to a status
(below). Authentication failure is just a dispatch that never reached the module.

For services that do not authenticate the caller — a public endpoint, a demo, an
internal tool — the adapter ships `anonymous_origin`, the extractor used in the
builder above. It produces a `BaseOrigin::Anonymous` and takes its correlation
id from the inbound `traceparent`'s trace id when one is present, or generates a
fresh `CorrelationId` (via `getrandom`, the kit's concrete-RNG pattern) when it
is absent. That single helper closes the loop between W3C tracing and audit
correlation, which is the next section.

## The traceparent edge

[Trace context](trace-context.md) built `TraceContext` and the total
`traceparent` parser, then stopped at the string boundary — and said explicitly
that reading the header off an inbound request was the adapter's job, landing
with this crate. This is where that promise is kept.

Per request the adapter parses the inbound `traceparent` header best-effort,
takes its `trace_id`, and seeds the dispatch correlation from it, then echoes the
context back on the response. Best-effort means a missing or malformed header is
never fatal — the parser is total (it cannot panic on bytes from an untrusted
peer), and when there is nothing usable the adapter falls back to a generated
correlation. The payoff is that the W3C trace id and the audit-chain
`correlation_id` become *the same value*: filter the audit chain by that id and
you have every audited action this request caused, and the same id appears in the
caller's distributed trace. One identifier, both worlds — the DORA Art. 17
attribution story from the trace-context and audit-chain chapters, now spanning
the wire.

Per-request *span minting* — giving each inbound request a fresh span id under
the inbound trace — is deferred. The minimal edge seeds the correlation and
echoes the context; that is what the compliance rows need today.

## DispatchError to HTTP status

Every way a dispatch can fail maps to exactly one status, and the adapter owns
that table so your module never thinks about HTTP:

| `DispatchError` | Status | Body |
|---|---|---|
| `Unauthorized` | 401 | JSON error |
| `Invalid { message }` | 400 | JSON error, **with** the message |
| `UnknownModule` | 404 | JSON error |
| `Module { module, .. }` | 500 | JSON error, **module name only** |

Two of these encode a deliberate disclosure decision. `Invalid` is client-facing
validation — the caller sent something the operation rejected — so its `message`
is returned in the body to tell them what to fix. `Module`, by contrast, is an
*internal* failure inside the module's own logic; the adapter returns the module
name (so an operator knows which module raised it) but **not** the underlying
source, so the wire never leaks internals like a backend error string or a stack
detail. The boundary between "tell the client" and "tell the operator" is drawn
in the status table, once, for every route.

## Serving the router

The adapter produces a `Router` and stops. It pulls in **no** tokio feature and
**no** TLS — serving is the consumer's job, with the consumer's runtime:

```rust
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api = Api::new(Arc::new(runtime), anonymous_origin)
        .route::<Say>(Method::POST, "/echo")
        .into_router();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:8080").await?;
    axum::serve(listener, api).await?;
    Ok(())
}
```

This mirrors the runtime's own discipline: the runtime trait crates only
*produce* futures and let the edge drive them, and the adapter only *produces* a
router and lets the edge serve it. Your `#[tokio::main]` is the one place the
executor is chosen — the adapter has no opinion about which tokio, which thread
count, or how the socket is bound.

TLS is **not in the kit**, and that is the same call the Postgres backend made
about transport encryption (ADR 0015): a TLS feature would pull `ring` or
OpenSSL, which are off the workspace's `cargo deny` allow-list, and termination
is a deployment concern — a reverse proxy, a service mesh, or the consuming
app's own `axum` TLS wiring, unioned in via Cargo. The adapter speaks plaintext
HTTP and leaves the encrypted edge to the operator who owns the certificates.

## Reaching it through the facade

As with every runtime-tier crate, the facade re-exports the adapter behind a
feature:

```toml
[dependencies]
themelio = { version = "0.1", features = ["api-axum"] }
```

Enabling `api-axum` makes the builder available as `themelio::api_axum`. Depend
on `themelio-apis` (with its `axum` feature) directly if you want a tighter tree; either way you reach
the same `Api`, `anonymous_origin`, and the `axum::Router` it produces — the one
adapter idiom the library lets out, owned by the one crate allowed to own it.
