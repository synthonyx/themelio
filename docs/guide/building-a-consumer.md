# Building a consumer

The previous chapters taught the primitives one at a time: a [`Clock`](trusted-time.md)
that reports its own divergence bound, and a [tamper-evident audit chain](audit-chain.md)
that any consumer can build and verify. This chapter puts them together the way a
real product does, and answers the question the whole architecture is built to
answer: *when a regulated product is built against the spine, does the spine stay
mechanism-neutral, or does it grow a product-shaped type to make the product's
job easier?*

The worked example is `examples/compass-slice/` — a thin GRC (governance / risk
/ compliance) vertical in the shape of [Compass](../consuming-themelio.md#compass--the-grc-beachhead-that-proves-the-spine),
the planned commercial product. It ingests business events into a real BLAKE3
audit chain, defines a product control catalogue, asserts the MiFID II RTS 25
clock-divergence obligation over the chain, and prints a compliance report. You
can run it:

```sh
cargo run -p compass-slice     # prints a compliance report against the real host clock
cargo test -p compass-slice    # the same logic asserted deterministically
```

It is deliberately *thin*. It uses M1 primitives only — trusted time and the
audit chain — with none of the runtime tier (no async, no storage, no HTTP), and
it asserts the divergence predicate only; the erasure predicate waits on the
classification and `Erasable` primitives. A thin slice is enough to answer the
question honestly, which is the point.

## Depend on the facade, narrowly

A downstream service depends on the `themelio` facade and enables only the
features it uses. The slice needs the hosted clock and the audit chain, so its
manifest is exactly that and nothing more:

```toml
[dependencies]
themelio = { version = "0.1", features = ["audit", "clock"] }
```

Notice what the package itself is *not*: it is named `compass-slice`, not
`themelio-something`, and it sets `publish = false`. It is a consumer, not a
member of the library — the same posture a real product repo takes. The facade
re-exports the spine under `themelio::foundation`, the hosted clock under
`themelio::clock`, and the audit ports under `themelio::audit`, so a consumer
reaches everything through one dependency.

## Ingest evidence into the chain

A GRC product ingests events from the systems it governs and records them as
attributable, tamper-evident evidence. An `Event` here is a *product* type — a
principal and an opaque action label — and ingestion turns each event into the
spine's `AuditRecord`, stamped with a reading from the injected `Clock`, then
links it into a BLAKE3 chain:

```rust
pub fn ingest<C: Clock>(
    clock: &C,
    events: Vec<Event>,
) -> Result<Vec<AuditEntry<Blake3>>, ChainError> {
    let records = events
        .into_iter()
        .map(|event| event.into_record(clock.now()))
        .collect();
    chain_records(records)
}
```

The `Clock` is a type parameter, not a hardcoded source, which is what lets the
runnable demo stamp readings from the real host (`SystemClock`) while the test
suite stamps dictated readings from a `MockClock` — the same ingestion path,
deterministic under `cargo test`. Each record carries the principal as an
`OriginSnapshot::Principal`, a `CorrelationId::NIL` (this slice does not
correlate across a request), and the action as the opaque `action` label the
[audit-chain chapter](audit-chain.md) describes. Linking uses
`AuditEntry::genesis` for the first record and `AuditEntry::link` thereafter,
exactly as that chapter shows — no product machinery, just the spine constructors.

## Define a product Control

Here is the load-bearing move. A regulatory obligation becomes a `Control` — a
catalogue entry mapping an id and a plain-language description to a chosen
divergence bound:

```rust
pub struct Control {
    pub id: &'static str,
    pub description: &'static str,
    pub max_divergence: Duration,
}
```

`Control` lives in the consumer crate, not in the spine, and that placement is
the entire argument. *Which* divergence bound discharges *which* regulation for
*which* workload is a product decision — RTS 25 offers tiers (1 s, 1 ms, 100 µs)
and choosing among them is policy, recorded as [RR-1](../review-register.md): the
tier is the product's call, not the library's. The spine supplies the
mechanism-neutral pieces — the `Traceability` bound a reading carries and the
`traceable_within` predicate that tests it — and Compass supplies the mapping
from those pieces to a customer-facing control. A `Control`-shaped type in
`themelio-foundation` would be a framework leaking into the vocabulary, which the
[philosophy chapter](philosophy.md) and [CLAUDE.md](../../CLAUDE.md) forbid.

## Assert the predicate, read the report

Evaluating a control over a chain is a fold: the report is satisfied iff every
entry's reading is traceable within the control's bound, and any entry that is
not contributes its sequence number to the violations.

```rust
pub fn evaluate<H: Hasher>(&self, chain: &[AuditEntry<H>]) -> ComplianceReport {
    let violations: Vec<u64> = chain
        .iter()
        .filter(|entry| !entry.record.time.traceable_within(self.max_divergence))
        .map(|entry| entry.sequence)
        .collect();
    ComplianceReport {
        control_id: self.id,
        satisfied: violations.is_empty(),
        entries_evaluated: chain.len(),
        violations,
    }
}
```

`ComplianceReport` is, again, a product type — the customer-facing verdict, not a
spine concept. Two properties are worth dwelling on, because they are what makes
the evidence honest:

**Integrity and trust are orthogonal.** `evaluate` reads only the readings; it
does *not* re-verify the chain. `verify_chain` is the separate concern that
proves nothing was tampered with or reordered. An entry stamped by an
`Unverified` clock violates the divergence control yet leaves the chain's
integrity untouched — a chain can be perfectly intact and still fail RTS 25, and
the slice keeps the two checks distinct exactly as the regulation's evidence
must. The test `undisciplined_entry_violates_control_but_chain_still_verifies`
asserts precisely this.

**The slice tells the truth about the host clock.** Run `cargo run -p compass-slice`
on an ordinary NTP-disciplined machine and you will typically see the demo
*pass* the 1 s RFQ tier and *fail* the 100 µs HFT tier — because a chrony-class
host genuinely is not within 100 µs of UTC, and `SystemClock` reports that bound
honestly rather than inventing precision it lacks (see [trusted time](trusted-time.md)
on how `adjtimex` derives the bound). A compliance tool that claimed otherwise
would be the bug; this one surfaces the real bound and lets the control decide.

## The finding

The reason this slice exists is not the feature — it is the experiment. M2 asked:
*can a real product be built against the spine without the spine growing a
product-shaped type?* The answer, confirmed against the M1 commit, is yes: the
spine crates were byte-for-byte unchanged. Every product concept —`Event`,
`Control`, `ComplianceReport`, the regulation-to-tier mapping, the chosen RTS 25
bound — lives in the consumer, expressed as policy over mechanism-neutral
primitives. The spine supplied the bound and the predicate; the product supplied
which bound satisfies which regulation for which workload.

That is the discipline the whole library is organised around, stated in
[Philosophy](philosophy.md) and the four consumer rules in
[consuming Themelio](../consuming-themelio.md#the-shared-model-read-first-every-project):
you profile over the spine, you do not grow it. The promotion rule (the
[rule of three](../consuming-themelio.md#the-shared-model-read-first-every-project))
holds the line — a primitive earns its place in the spine at the *second*
consumer, never the first. When you build your own consumer, treat a tempting
new spine type as a smell: ask whether it is a missing *primitive* (two consumers
need it — generalise) or missing *policy* (build it where it belongs, in your
repo).

> Compass keeps its own product-level control catalogue, distinct from the
> library's compliance matrix. The matrix in [`docs/compliance.md`](../compliance.md)
> proves the *primitive* exists and is tested; a product's catalogue proves a
> *customer's obligation* is met by profiling those primitives. This slice is the
> concrete realisation of the "two matrices, kept distinct" point in
> [consuming Themelio](../consuming-themelio.md#compass--the-grc-beachhead-that-proves-the-spine) —
> do not collapse them.
