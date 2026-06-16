# ADR 0005 — Async dispatch / runtime model

- Status: accepted
- Date: 2026-06-08

## Context

The spine carries the `Config` seam (ADR 0001, M3 Phase 1) but nothing that
*runs* a module. M3 Phase 2 adds the hosted runtime: how an RTM is composed,
how a call is dispatched, how it reaches its wired ports, and how storage is
shaped. These are runtime-tier decisions (async, `tokio`, heavy deps) and must
not leak into the spine. This ADR pins the minimal model the DoD needs — "a
minimal service composes RTMs and runs" — and explicitly defers the parts that
are not yet earned.

## Decision

**Async runtime: `tokio`, at the edge only.** The hosted tier standardises on
`tokio` as its executor — but the runtime *trait* crates (`themelio-runtime`,
`themelio-storage`) are deliberately **executor-agnostic**: they only *produce*
`impl Future + Send`, so they take no `tokio` dependency. `tokio` appears where
futures are actually executed — the service/demo edge (and later the API
adapters). This keeps the runtime traits portable and the dependency surface
minimal, while still being squarely runtime-tier (`std`, async).

**Async-in-traits via RPITIT + `Send`.** Dispatch and storage trait methods
return `impl Future<Output = …> + Send` rather than bare `async fn`, so the
returned futures are `Send` and usable on tokio's multi-threaded runtime. This
keeps the traits dependency-free (no `async-trait`/`trait-variant` crate). MSRV
1.86 supports RPITIT.

**`Module` + `DispatchAsync<Op>`.** A module declares its `Config` once:

```rust
pub trait Module: Send + Sync { type Config: Config; }
```

and implements one `DispatchAsync<Op>` per operation it serves:

```rust
pub trait DispatchAsync<Op>: Module {
    type Output: Send;
    fn dispatch(&self, cx: &Context<Self::Config>, origin: &<Self::Config as Config>::Origin, op: Op)
        -> impl Future<Output = Result<Self::Output, DispatchError>> + Send;
}
```

Operation-keyed dispatch (rather than one giant entry enum) keeps each operation
strongly typed in and out.

**`Context<C>` lends the Config-wired ports.** The runtime owns the port
instances and lends them to a dispatch through a `Context<C>`: `cx.now()` reads
`C::Clock`; `cx.record(rec)` appends to `C::Audit` (behind a `std::sync::Mutex`,
since `AuditLogger::append` takes `&mut self` and the sink is shared). A
`std`—not async—mutex is correct here precisely because `append` is synchronous:
no guard is ever held across an `.await`, and the `+ Send` bound on the dispatch
future makes the compiler *enforce* that (a `std` `MutexGuard` is not `Send`, so
holding one across a yield would fail to compile). The audit sink's error and
any operation error compose into `DispatchError` via
`DispatchError::module(C::MODULE, e)` — `AuditLogger::Error` already satisfies the
`Error + Send + Sync + 'static` bound that constructor needs.

**The RTM does its own attribution — so `OriginTrait::snapshot()` is *not*
needed.** A dispatch always knows its concrete `Config::Origin` type, so when it
records an audit entry it builds the `OriginSnapshot` from that concrete origin
itself. The generic origin→`OriginSnapshot` method the API-stability review
flagged would only be needed if the *runtime* attributed without knowing the
type; in this model it never does. The deferral from M3 Phase 1 is therefore
resolved as "not required", not merely postponed — and `OriginSnapshot` keeps
its current `System | Principal` shape (no forced `Anonymous` enrichment, no
audit-encoding change).

**`Storage` is not in `Config`.** A module holds its own `Backend` (injected at
construction, e.g. `struct Ledger<B: Backend>`), because different modules use
different stores and storage is not part of the per-module compliance seam. The
`Backend` trait (CRUDP, async, byte keys/values) lives in `themelio-storage`;
the in-memory impl in `themelio-storage-memory`.

**`RuntimeBuilder` / `Runtime` — single-module composition for now.**
`RuntimeBuilder` wires the ports + a module and runs `Hooks::on_boot`;
`Runtime::call` dispatches; `Runtime::shutdown` runs `Hooks::on_shutdown`.
`Hooks` (`on_boot`/`on_idle`/`on_migrate`/`on_shutdown`) are async with
`Ok(())` defaults.

## Consequences

- **Deferred, explicitly:** heterogeneous multi-module composition and the
  `compose_runtime!` macro (today a runtime hosts one module — the seam
  generalises, the ergonomics come later); the synchronous `Dispatch` trait
  (no consumer needs a non-blocking in-process path yet); `Backend`
  retention/erasure hooks and the `Erasable`/classification primitives they need
  (M4); the storage-memory CRUDP *compliance* test (the matrix's storage rows
  stay `PLANNED` until then).
- `OriginTrait` stays minimal (`correlation_id()` only); the deferred
  `snapshot()` is now decided against rather than pending.
- The runtime tier owns `tokio`; spine purity is unaffected (the spine never
  sees a future).
- Byte-keyed CRUDP means the `Backend` has no serialization opinion; a higher
  layer maps domain types — kept out of M3.
