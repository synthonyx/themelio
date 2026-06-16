# Composing a service

The earlier chapters taught the spine primitives one at a time — a [`Clock`](trusted-time.md)
that reports its own divergence bound, a [tamper-evident audit chain](audit-chain.md),
and the discipline of [building over the spine](building-a-consumer.md) rather
than growing it. Those chapters stopped short of *running* anything: they
showed primitives and a thin batch consumer, not a service that takes requests,
mutates state, and records what it did.

This chapter closes that gap. M3 landed the hosted runtime tier — the seam that
turns a configured module into something you can call. We will walk the worked
example `examples/minimal-service/` end to end: a `Ledger` module that holds an
in-memory store and serves two operations, `Transfer` and `GetBalance`. A
transfer reads two balances, moves funds with safe math, persists the result,
and records an attributed audit entry. You can run it:

```sh
cargo run -p minimal-service     # seeds two accounts, transfers, prints balances
cargo test -p minimal-service    # the same logic asserted deterministically
```

Two design points run through the whole chapter, and they are the reason the
runtime is shaped the way it is. First, the runtime is **executor-agnostic**:
the trait crates only *produce* futures, and `tokio` enters only at the service
edge. Second, a module does its **own audit attribution**, because it always
knows its concrete origin type — a fact that retired a primitive we thought we
would need. Both are recorded in [ADR 0005](../adr/0005-async-dispatch-runtime-model.md);
this chapter shows them in code.

## Declare the Config

A module's `Config` is the dependency-injection seam: a single type that names
the ports and policy types the module runs against. It carries no data — it is a
type-level wiring diagram. The ledger's is exactly that:

```rust
pub struct LedgerConfig;

impl Config for LedgerConfig {
    const MODULE: &'static str = "ledger";
    type RuntimeEvent = LedgerEvent;
    type Event = Transferred;
    type Error = LedgerError;
    type Origin = BaseOrigin<PrincipalId>;
    type Clock = SystemClock;
    type Audit = FileAuditLogger;
}
```

The associated types are the choices a service makes once. `Clock` and `Audit`
are the wired ports — here the hosted `SystemClock` and the BLAKE3-chained
`FileAuditLogger` from the [time](trusted-time.md) and [audit](audit-chain.md)
chapters. `Origin` is the caller-identity type; the ledger uses `BaseOrigin<PrincipalId>`,
which carries either a `User { principal, correlation_id }` or a `System`
caller. `Error` is the module's own typed error, and `MODULE` is the string that
tags every `DispatchError` this module produces, so a failure in a composed
system says *which* module raised it.

Notice what is **not** in `Config`: storage. A module holds its own `Backend`
(below), because different modules use different stores and storage is not part
of the per-module compliance seam. That is a deliberate decision, not an
oversight — ADR 0005 records it.

## The module owns its storage

The `Ledger` is a plain struct that holds a `Backend`. The demo uses
`MemoryBackend` from `themelio-storages`' `memory` backend (its default
feature) — a `BTreeMap` behind a mutex, the in-memory CRUDP backend meant for
tests and cache-tier modules:

```rust
pub struct Ledger {
    backend: MemoryBackend,
}

impl Module for Ledger {
    type Config = LedgerConfig;
}

impl Hooks for Ledger {}
```

`Module` is the one-line declaration that ties the concrete type to its
`Config`. `Hooks` is the lifecycle trait every module implements — `on_boot`,
`on_idle`, `on_migrate`, `on_shutdown`, all defaulted to `Ok(())`. An empty
`impl Hooks for Ledger {}` opts into the defaults; override a hook only when the
module has work to do at that point (a retention sweep in `on_idle`, say — which
arrives with the retention primitives in M4).

The `Backend` trait is async CRUDP over opaque byte keys and values — create,
read, update, delete, paginate — with no serialization opinion. A module maps
its domain types to bytes itself; the ledger encodes balances as little-endian
`u64`. Because the trait methods return `Send` futures, one backend is shareable
across async tasks. Storage is injected at construction (`Ledger::new(backend)`),
so a test can hand the module a `MemoryBackend` and a production wiring can hand
it a real one without the module changing.

## Implement a DispatchAsync per operation

Dispatch is **operation-keyed**: rather than one giant request enum, a module
implements `DispatchAsync<Op>` once per operation type it serves. Each operation
stays strongly typed in and out. The transfer is the interesting one:

```rust
impl DispatchAsync<Transfer> for Ledger {
    type Output = AuditEntry<Blake3>;

    async fn dispatch(
        &self,
        cx: &Context<LedgerConfig>,
        origin: &BaseOrigin<PrincipalId>,
        op: Transfer,
    ) -> Result<AuditEntry<Blake3>, DispatchError> {
        let from_balance = self.balance(&op.from).await?;
        let to_balance = self.balance(&op.to).await?;

        // Safe math: a short balance or an overflow is a typed error.
        let from_after = from_balance
            .checked_sub(op.amount)
            .ok_or(LedgerError::InsufficientFunds { account: op.from.clone() })?;
        let to_after = to_balance
            .checked_add(op.amount)
            .ok_or(LedgerError::BalanceOverflow)?;

        self.set_balance(&op.from, from_after).await?;
        self.set_balance(&op.to, to_after).await?;

        // ... attribute and record (next section)
    }
}
```

A few things are load-bearing here. The arithmetic is `checked_sub` /
`checked_add` returning typed `LedgerError` variants — never a bare `-` or `+`,
which the workspace's safe-math lint rejects and which would be a silent wrap or
panic in a balance. The early `?` returns mean an insufficient-funds transfer
leaves storage untouched: nothing is written until both checks pass. And the
module's `LedgerError` composes into `DispatchError` through a `From` impl that
tags it with `LedgerConfig::MODULE`, so the runtime surfaces a
`DispatchError::Module { module: "ledger", .. }` — which the test asserts on.

The signature is `async fn`, but the trait declares the method as returning
`impl Future<Output = ...> + Send`. The `+ Send` bound is not decoration: it is
what lets the future run on a multi-threaded executor, and — as the next section
shows — it is what makes the compiler enforce a correctness property for free.

`GetBalance` is the trivial counterpart: it reads one balance and returns a
`u64`, recording nothing. A read does not belong on the audit chain.

## Read time and record audit through the Context

The dispatch never holds the clock or the audit sink directly. The runtime owns
the port instances and lends them through a `Context<C>`. Inside a dispatch,
`cx.now()` reads the configured `Clock`, and `cx.record(record)` appends to the
configured `Audit` sink, returning the linked entry:

```rust
// The module attributes the entry itself — it knows its concrete origin type.
let who = match origin.principal() {
    Some(principal) => OriginSnapshot::Principal(principal.clone()),
    None => OriginSnapshot::System,
};
let record = AuditRecord::new(cx.now(), who, origin.correlation_id(), "ledger.transfer");
let entry = cx.record(record)?;
Ok(entry)
```

This is the self-attribution point. The dispatch builds the `OriginSnapshot`
from its own concrete `origin` — it knows the type, so it maps `BaseOrigin`'s
principal to a snapshot directly. We had expected to need a generic
`OriginTrait::snapshot()` so the *runtime* could attribute without knowing the
origin type; in this model the runtime never attributes, the module always does,
and the method turned out not to be needed. ADR 0005 records that deferral as
*resolved against*, not merely postponed — `OriginSnapshot` keeps its
`System | Principal` shape unchanged.

The `Context` keeps the audit sink behind a `std::sync::Mutex`, not an async
one, and that is a deliberate and safe choice. `AuditLogger::append` is
*synchronous* — it flushes and links a record without awaiting — so the lock is
acquired and released entirely within `cx.record`, never held across an
`.await`. The `+ Send` bound on the dispatch future makes the compiler *enforce*
this: a `std` `MutexGuard` is not `Send`, so if you ever held one across a yield
point the future would stop compiling. The bound you added for the executor
doubles as a proof that the synchronous lock is used correctly.

## Wire it with RuntimeBuilder, then call

Composition is the edge — and the *only* place `tokio` appears. The runtime
core and the base `Backend` trait (`themelio-runtime`, `themelio-storages`) take
no async-runtime dependency at all;
they only produce `impl Future + Send`. The service binary is where those
futures are actually driven, so the service binary is where `tokio` lives:

```rust
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let backend = MemoryBackend::new();
    backend.create(b"alice", 100u64.to_le_bytes().to_vec()).await?;
    backend.create(b"bob", 0u64.to_le_bytes().to_vec()).await?;

    let runtime = RuntimeBuilder::new(
        SystemClock::new(),
        FileAuditLogger::open(&path)?,
        Ledger::new(backend),
    )
    .build()
    .await?;
    // ...
}
```

`RuntimeBuilder::new(clock, audit, module)` takes the two wired ports and the
module, `build().await` runs the module's `on_boot` hook and yields a `Runtime`.
From there, `runtime.call(&origin, op).await` dispatches an operation to the
module, picking the right `DispatchAsync<Op>` by the operation type:

```rust
let origin = BaseOrigin::User {
    principal: PrincipalId::new("user:alice"),
    correlation_id: CorrelationId::from_bytes([1u8; 16]),
};

let entry = runtime
    .call(&origin, Transfer { from: "alice".into(), to: "bob".into(), amount: 30 })
    .await?;
println!("transfer recorded at audit sequence {}", entry.sequence);

let alice = runtime.call(&origin, GetBalance { account: "alice".into() }).await?;
```

`runtime.shutdown().await` runs `on_shutdown` and consumes the runtime. The
genesis transfer lands at audit sequence `0`, and after moving 30 from a balance
of 100 the accounts read 70 and 30 — which is exactly what
`examples/minimal-service/tests/transfer.rs` asserts deterministically.

## What this hosts, and what it does not yet

A runtime today hosts **one** module. Heterogeneous multi-module composition and
a `compose_runtime!` macro to wire several modules under one runtime are deferred
— the seam generalises, the ergonomics come later. The synchronous `Dispatch`
trait (for an in-process, non-blocking path) is likewise deferred until a
consumer needs it. Storage is CRUDP only: retention and GDPR-erasure hooks wait
on the classification and `Erasable` primitives, which land in M4. And exposing
a runtime over HTTP without leaking adapter idioms is the job of a later adapter
chapter, once that crate exists. All of these deferrals are explicit in
[ADR 0005](../adr/0005-async-dispatch-runtime-model.md) — they are listed there
so the runtime stays honest about what it earns now versus later.

The shape, though, is the lesson: a module declares a `Config`, holds its own
storage, implements one dispatch per operation, and reads time and records audit
through a lent `Context` — all of it executor-agnostic, with `tokio` confined to
the edge and the audit attribution done by the module that knows its own origin.
That is the runtime seam the rest of the hosted tier builds on.
