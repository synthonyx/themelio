# The compliance vocabulary

Two chapters in, you have the time and audit primitives. This chapter covers the
rest of the spine's compliance vocabulary: the types that let a value *carry its
own regulatory meaning* through your service. Personal data that knows it is
personal data redacts itself in logs and routes itself for erasure; a credential
that knows it is a secret refuses to be printed, logged, or serialised. You do
not bolt compliance on at the edge — you tag the value once, at its source, and
the type system carries the obligation everywhere it travels.

Everything here lives in the spine — the foundation core plus its `compliance`
feature module (`themelio_foundation::compliance`) — so it is `no_std`,
synchronous, and available unchanged to a hosted service and to the EOS kernel
alike.

## Tagging personal data with `Pii<T, C>`

A `String` holding an email address and a `String` holding a SKU are the same
type to the compiler, and that is exactly the problem: nothing stops the email
from being logged, exported, or stored without the handling its category
demands. `Pii<T, C>` fixes that by making the *category* part of the type:

```rust
use themelio_foundation::pii::Pii;
use themelio_foundation::compliance::{Personal, Sensitive};

let email: Pii<String, Personal>  = Pii::new("ada@example.com".into());
let health: Pii<String, Sensitive> = Pii::new("blood type AB-".into());
```

The category `C` is a zero-sized marker — it costs nothing at runtime and rides
entirely in the type. The value inside is reachable only through `get()` (borrow)
or `into_inner()` (unwrap), so reading personal data is always a deliberate act,
not something that happens implicitly when you format or pass the value around.

The payoff is `Debug`. A `Pii` never prints its contents — it prints its
*category* and redacts the rest:

```rust
assert_eq!(format!("{email:?}"),  "Pii<personal>(<redacted>)");
assert_eq!(format!("{health:?}"), "Pii<sensitive>(<redacted>)");
```

So the moment a value is tagged, it is safe to drop into a log line or a
`#[derive(Debug)]` struct: the category surfaces (useful — you can see *that*
personal data flowed here) while the value stays hidden. `category()` exposes the
same label as a string when you need to route on it at runtime.

### Why the categories live in the `compliance` module, not the core

`Pii<T, C>` and the `PiiCategory` trait live in the always-on foundation core,
but the concrete categories — `Personal`, `Pseudonymous`, `Sensitive` — live in
the `compliance` feature module (`themelio_foundation::compliance`). This is the
spine's "no framework-named types" rule (`CLAUDE.md`) playing out: `PiiCategory`
is mechanism-neutral, so it belongs in the core; `Sensitive` is GDPR Art. 9
taxonomy, so it belongs in the one module permitted regulation-flavoured names.
The core gains no framework name, and a value reads as
`Pii<String, themelio_foundation::compliance::Sensitive>`.

If your product needs categories the GDPR markers do not cover, define your own
zero-sized type and `impl PiiCategory for it` — the trait is the seam, the
markers are just the spine's defaults. The decision is recorded in
[ADR 0008](../adr/0008-pii-classification-and-erasure.md).

## Wrapping credentials in `Secret<T>`

`Pii` redacts in `Debug` but is otherwise an ordinary value — it serialises, it
travels on the wire. A password, an API key, or a private key needs more than
redaction: it must never be printed, never reach the wire, and not linger in
memory after use. That is `Secret<T>`:

```rust
use themelio_foundation::secret::Secret;

let token = Secret::new(api_key_bytes);   // T: Zeroize
```

Three guarantees come with the wrapper:

- **Redacted `Debug`.** It prints `Secret(<redacted>)`, and does not even require
  `T: Debug` — there is no path by which the inner value formats.
- **Never serialisable, never `Display`.** `Secret` implements no `Serialize` and
  no `Display`, *even when the `serde` feature is on*. A credential cannot reach
  the wire or be interpolated into a message; both are compile-fail doctests, so
  the guarantee is proven, not promised.
- **Scrub on drop.** When the `Secret` is dropped, it zeroes its contents through
  the `Zeroize` port.

Access is deliberately explicit through `expose_secret()`:

```rust
let key: &[u8] = token.expose_secret();   // a greppable, intentional act
```

The method is named so that exposing a secret shows up in a code review and a
grep, rather than slipping in through a `Deref` or an `as_ref` you would not
notice.

### The `Zeroize` port: best-effort in the spine, hardened by you

`Secret<T>` requires `T: Zeroize`, a spine trait with one method:

```rust
pub trait Zeroize {
    fn zeroize(&mut self);
}
```

The spine ships best-effort impls for the types it can scrub in safe code —
integers, `[u8; N]`, `&mut [u8]`, `Vec<u8>` — overwriting the bytes with zero and
passing the buffer through `core::hint::black_box` to discourage the optimiser
from eliding the write.

Here is the honest limitation, and it is worth understanding rather than
papering over. The spine is `forbid(unsafe_code)`, which rules out the *volatile
writes plus compiler fence* that make zeroization airtight. `black_box` is a
hint, not a guarantee. So the spine guarantees the *shape* of a secret — always
redacted, never serialised, scrub-*attempted* on drop — while the *strength* of
the scrub is a port choice, exactly as the hasher is (ADR 0003). A consumer that
needs the hardened guarantee implements `Zeroize` for its secret types via the
audited `zeroize` crate, in the runtime tier or its own crate, and gets the
volatile scrub without the spine ever depending on `unsafe`.

Note one consequence: `String` exposes no safe `&mut [u8]`, so it gets no
built-in `Zeroize`. Wrap the bytes (`Secret<Vec<u8>>`) or supply a
`zeroize`-backed impl. The full reasoning is [ADR 0007](../adr/0007-zeroize-spine-port.md).

This `Secret<Vec<u8>>` is exactly how a password plaintext crosses into the
runtime-tier hasher — see [Hashing passwords](passwords.md), where
`Argon2Password` takes the credential as a `Secret` so it never logs, serialises,
or lingers.

## The classification taxonomy

Beyond tagging individual values, the spine carries the ordered vocabulary a
service uses to classify *events and incidents*. These live in the `compliance`
feature module:

```rust
use themelio_foundation::compliance::{Severity, IncidentClass, Nis2Class};
```

`Severity` is ordered `Info < Low < Medium < High < Critical`, so a consumer can
threshold against it — for example, escalating on `>= Severity::High`.
`IncidentClass` is ordered `Minor < Significant < Major` for ICT/security
incidents that DORA and NIS2 profile their reporting thresholds over. `Nis2Class`
marks the two NIS2 entity tiers (`Important`, `Essential`).

Two properties matter when you build on these. They are `#[non_exhaustive]`, so
match them with a wildcard arm — new variants will land. And the ordering is
**append-only at the high end**: a new tier is added above `Critical` or `Major`,
never inserted in the middle, because inserting would silently shift every
consumer's threshold. You can rely on the order as a committed contract.

What the spine deliberately does *not* carry is the *threshold itself*. Whether
DORA Art. 19 fires at `>= Critical`, and which incidents count as `Major`, is your
product's policy — the spine gives you the ordered taxonomy to express that
policy over, not the policy. This is the "primitives that profile" rule: the
mapping from these primitives to a specific framework obligation lives in
[`compliance.md`](../compliance.md), not in the types.

## Erasure: `DataSubjectId` and `Erasable`

GDPR Art. 17 — the right to erasure — needs two things from a value: a way to say
*which subject* its data belongs to, and a way to scrub itself. The spine defines
both. `DataSubjectId` is an opaque subject identifier (its meaning — a user id, a
hashed token — is your policy), and `Erasable` is the trait a value implements:

```rust
use themelio_foundation::compliance::{DataSubjectId, Erasable};

pub trait Erasable {
    fn subject_id(&self) -> &DataSubjectId;
    fn erase(&mut self);
}
```

A type implements `Erasable` to declare its owning subject and to scrub the
subject's data in place when an erasure request arrives.

`Erasable` is the spine *trait surface*: a value declaring its owning subject
and knowing how to scrub itself in place. What it does not, and cannot, do is
reach into a storage backend — that is runtime-tier work, and it is the subject
of the next section.

## Erasing from the backend: soft delete, purge, and tombstones

A value that knows how to scrub itself is half the story; a regulated service
also has to erase the *persisted* copy, and GDPR asks for two different things
there. Art. 17 (the right to be forgotten) wants the data and every trace of it
gone. But Art. 5(1)(e) storage limitation and Art. 30 records of processing want
the opposite for a routine deletion: the personal data leaves the active view,
yet the *fact* that a deletion happened — and who ordered it — is retained as a
record. One delete cannot satisfy both, so the runtime tier gives you two.

The base CRUDP `Backend` (the byte store a module holds, covered in
[Composing a service](composing-a-service.md)) stays deliberately byte-opaque
and compliance-free. The erasure capability is a separate, opt-in trait in
`themelio-storages` that builds on it:

```rust
use themelio_foundation::origin::OriginSnapshot;

pub struct Tombstone { pub origin: OriginSnapshot }

pub trait ErasableBackend: Backend {
    fn soft_delete(&self, key: &[u8], origin: OriginSnapshot)
        -> impl Future<Output = Result<(), Self::Error>> + Send;
    fn purge(&self, keys: &[&[u8]])
        -> impl Future<Output = Result<(), Self::Error>> + Send;
    fn tombstone(&self, key: &[u8])
        -> impl Future<Output = Result<Option<Tombstone>, Self::Error>> + Send;
}
```

`soft_delete` removes a key's value from the active view — base `read` and
`paginate` no longer see it — but leaves a `Tombstone` recording the `Origin`
that ordered the deletion. The deletion is idempotent and keeps the *first*
attribution, so a repeated request does not rewrite who did it. `tombstone(key)`
reads that record back, which is what an Art. 30 audit asks for. `purge` is the
Art. 17 hard erasure: it removes a key set *and* its tombstones, leaving no
trace. The `memory` backend's `MemoryBackend` implements all three (its
store becomes entries that are either `Live` or `Tombstoned`).

Note what the tombstone does *not* carry: a deletion *time*. The when/who/why of
a delete is the audit chain's job — your module records an `AuditEntry` through
`cx.record` when it deletes — so the backend stays free of a `Clock`. The
tombstone records only the `Origin`.

### Wiring Art. 17 in your product

The backend is byte-opaque about *subjects* on purpose: `purge` takes a key set,
not a `DataSubjectId`. Mapping a subject to the keys that hold their data is
*your* policy — the same separation as everywhere else in the spine, where the
primitive is mechanism-neutral and the framework mapping lives in the product.
So a right-to-erasure flow in a consumer looks like:

1. The subject exercises Art. 17. You resolve their `DataSubjectId` to the set of
   backend keys holding their data — via whatever index your product keeps (the
   cross-layer erasure cascade is the product's; see
   [`consuming-themelio.md`](../consuming-themelio.md)).
2. You call `purge(&keys)` on each `ErasableBackend` that holds them.
3. You record the erasure on the audit chain through `cx.record`, so the *fact*
   of the Art. 17 action is itself evidence — without retaining the erased data.

A *backend-native* erase-by-subject (an indexed delete the backend performs for
you) is deferred to M5.2 (see [Persistence](persistence.md)); today, on both the
in-memory and the Postgres backend, the subject→keys index is the product's. The
full reasoning is
[ADR 0009](../adr/0009-backend-erasure-and-tombstones.md); the spine half is
[ADR 0008](../adr/0008-pii-classification-and-erasure.md).

## Retention-by-age: storage limitation as a periodic sweep

Art. 17 is a *request* — a subject asks, you erase. Art. 5(1)(e) storage
limitation is the other direction: personal data must not be kept longer than
necessary, so it has to leave on its own once it has aged out, with no request
to trigger it. That is retention-by-age, and it needs the backend to know how
old each entry is — which means a clock in the storage tier.

The policy half is a mechanism-neutral value in the spine:

```rust
use themelio_foundation::compliance::RetentionPolicy;
use core::time::Duration;

let policy = RetentionPolicy::new(Duration::from_secs(90 * 24 * 60 * 60));
```

`RetentionPolicy` is a `Copy`, `#[non_exhaustive]` max-age (read back with
`policy.max_age()`) plus an `is_expired(now, written)` predicate (safe-math age
comparison — clock skew or overflow reads as *not* expired). The *duration* is
your policy: ninety days for one dataset, seven years for another. The spine
carries the value and the predicate, not the number.

The sweep half is an opt-in trait in `themelio-storages` that builds on `Backend`:

```rust
pub trait RetentionBackend: Backend {
    fn apply_retention(&self, now: TrustedInstant, policy: RetentionPolicy)
        -> impl Future<Output = Result<usize, Self::Error>> + Send;
}
```

`apply_retention` sweeps every entry older than `policy.max_age` and returns how
many it swept. Crucially, it reuses the tombstone mechanism from the previous
section: an expired entry becomes a `Tombstoned` entry attributed to
`OriginSnapshot::System` — the data is gone from the active view, but the record
that an automated sweep removed it stays, exactly as Art. 5(1)(e)/30 want for a
routine deletion.

For the backend to know an entry's age it must stamp a write-time, and that time
comes through the same `Clock` port as everywhere else (ADR 0002). So
`MemoryBackend` is now generic over its clock — `MemoryBackend<C: Clock =
NoClock>`:

```rust
// Retention disabled — the default. Existing call sites are unchanged.
let cache = MemoryBackend::new();              // MemoryBackend<NoClock>

// Retention enabled — inject a real clock so writes get a real timestamp.
let store = MemoryBackend::with_clock(clock);  // clock: impl Clock
```

`MemoryBackend::new()` still takes no argument and yields
`MemoryBackend<NoClock>`. `NoClock` is a deliberately safe default: it reports a
far-future instant, so every entry's age comes out negative and
`apply_retention` is a no-op. A backend you never meant to retain cannot
accidentally expire its data; retention is opt-in, switched on only by handing
the backend a real `Clock` through `with_clock`.

Where do you call the sweep? Retention is periodic, not request-driven, so the
runtime's `on_idle` hook (see [Composing a service](composing-a-service.md)) is
the natural home: read the current time with `cx.now()`, call
`apply_retention(now, policy)` on each retained backend, and let the system-
attributed tombstones accumulate. The when/who of each individual expiry is, as
with soft-delete, the audit chain's concern — record the sweep through
`cx.record` if your obligations want it on the evidence chain.

This completes GDPR Art. 5(1)(e) for the in-memory backend; the same sweep now
runs against the durable `PostgresBackend` (see [Persistence](persistence.md)),
which implements `RetentionBackend` identically. The reasoning is
[ADR 0010](../adr/0010-retention-by-age.md), which
builds on the tombstone mechanism of
[ADR 0009](../adr/0009-backend-erasure-and-tombstones.md).

## Reporting deadlines: a statutory clock the other way

`RetentionPolicy` answers "how *long* may I keep this?". The mirror-image
question — "how *soon* must I act?" — comes up the moment a regulation imposes a
notification window. DORA Art. 19 is the canonical case: a major ICT incident
must be reported within 24 hours of the firm becoming aware of it. The spine
carries the same shape of answer, a sibling deadline-policy primitive next to
`RetentionPolicy`:

```rust
use themelio_foundation::compliance::ReportingDeadline;
use core::time::Duration;

let deadline = ReportingDeadline::new(Duration::from_secs(24 * 60 * 60));
```

`ReportingDeadline` is, field-for-field, the dual of `RetentionPolicy`: a `Copy`,
`#[non_exhaustive]` window with a safe-math predicate, here
`is_overdue(now, detected)` — overdue once `now` is past `detected + window`,
with clock skew or overflow reading as *not yet overdue*. Where `is_expired`
asks whether something has aged out, `is_overdue` asks whether a clock has run
out. The *window* is your policy: 24 hours for DORA Art. 19, a different span for
a NIS2 Art. 23 notification. The spine carries the value and the predicate, never
the number — and, as the name discipline demands, the type is mechanism-neutral,
not `DoraDeadline`.

DORA Art. 19 needs no crate of its own — it is satisfied entirely by reuse of
three primitives you already have:

- `ReportingDeadline` is the **deadline clock** — the 24-hour window over
  `TrustedInstant`.
- The ordered `Severity` from the classification section above is the
  **reporting threshold**. The spine gives you the order; *your product* decides
  that an incident at `>= Severity::Critical` is the one Art. 19 fires on. That
  threshold is policy, not a spine constant.
- The audit chain is the **evidence**: recording the incident is an attributable
  `AuditRecord` whose action carries the classification, on the same hash-chained
  log everything else rides (see [The audit chain](audit-chain.md)). No new sink.

Two things stay deliberately the product's. The **threshold** — which severities
count as reportable — and the **notification channel** — who you actually send
the report to, and how — are both outside the spine. Themelio gives you the
deadline clock, the ordered severity to threshold against, and the evidence
chain; profiling those into "report a `>= Critical` incident to the competent
authority within 24h" is your service's policy. As with `RetentionPolicy`, a
statutory deadline should only be acted on over trusted time, so check
`now.traceable_within(bound)` before relying on the verdict — the bound, like the
threshold, is yours.

The end-to-end Art. 19 reuse — a `Critical` incident, the 24h
`ReportingDeadline`, and the attributable audit evidence — is proven under
`themelio-runtime`'s `audit` feature, in `tests/compliance_dora_incident.rs`, and the regulation →
primitive → test mapping is in [`compliance.md`](../compliance.md). The decision
to reuse rather than grow a dedicated incident crate is
[ADR 0017](../adr/0017-dora-incident-reporting-deadline.md).

## The optional `serde` feature

By default, the spine pulls *nothing* — with every feature off,
`themelio-foundation` is `no_std` and dependency-free, which is what lets the EOS
kernel depend on it with `default-features = false`. The regulatory taxonomy
(`compliance`) and numeric primitives (`primitives`) are themselves off-by-default
feature modules; serde support is another optional, off-by-default feature:

```toml
[dependencies]
themelio-foundation = { version = "0.1", features = ["compliance", "serde"] }
```

With the feature on, `Pii<T, C>` gets a **transparent** `Serialize`/`Deserialize`
that delegates to `T`: the wire bytes are exactly `T`'s, and the category rides in
the type on both ends, never in the payload. `DataSubjectId` (de)serialises as its
inner string. `Secret<T>` gets **no** serde impl, even with the feature on — a
credential must never reach the wire, and that is enforced, not merely omitted.

Enabling serde does not compromise the spine's "dependency-free" promise: that
promise is a property of the default (and kernel) build, and an optional,
default-off integration feature is permitted — [ADR 0008](../adr/0008-pii-classification-and-erasure.md)
records the reasoning, and the `spine-purity` gate checks the
`--no-default-features` build precisely so this stays true.
