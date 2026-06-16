# ADR 0020 — Money as a currency-tagged layer over Decimal

- Status: Accepted; implemented in M5 (built ahead of M2 at the owner's
  direction — the curated currency set and the `Money<SCALE>` shape remain
  revisitable when Compass, the first real consumer, lands)
- Date: 2026-06-09

Builds on **ADR 0019** (the `Decimal<const SCALE: u32>` primitive) — read that
first; this ADR assumes its representation, type-level scale, explicit rounding,
and stable-Rust constraint.

## Context

Monetary amounts appear throughout the v1 scope — ECSPR investment limits, MiFID
thresholds, PSD2 amounts. ADR 0019 deliberately kept currency *out* of the
`Decimal` primitive so the number stays reusable for rates, ratios, and
quantities, and named `Money { amount: Decimal<S>, currency }` as a profile to
be specified separately. This is that specification.

Money is its own type, not "a `Decimal` and a currency field passed around
together," because the type is what makes three guarantees hold *by
construction* rather than by reviewer vigilance — exactly the project's thesis
applied to financial data:

- **Currencies cannot be silently mixed.** Adding USD to EUR must not produce a
  meaningless number; the type refuses it.
- **The currency cannot be dropped.** An amount always travels with its
  currency, so no code path can lose track of what a figure denominates.
- **A split cannot create or destroy money.** Distributing an amount across N
  parts must sum back to exactly the original — no lost or conjured minor units.

The hard part of any money type is reconciling currency with `Decimal`'s
**type-level scale**, because different currencies have different natural
minor-unit precisions (JPY 0, most 2, BHD/KWD/OMR 3), and currency is runtime
data (it arrives on a transaction, not as a compile-time choice).

## Decision

Add `Money<const SCALE: u32>` to **`themelio-primitives`**, alongside `Decimal`:
`no_std`, dependency-free, `Copy`, signed, safe-math.

```rust
pub struct Money<const SCALE: u32> {
    amount: Decimal<SCALE>,   // the working precision
    currency: Currency,       // runtime; ISO 4217
}
```

**`SCALE` is the working precision, not the currency's minor unit.** It is a
type parameter (consistent with `Decimal` and with the project's compile-time
discipline), and it represents the precision the amount is *carried* at — which
may deliberately exceed the currency's settlement minor unit (e.g. accruing EUR
interest at scale 4 before settling at scale 2). Construction validates that
**`SCALE` ≥ the currency's minor-unit scale**, so a value can never *under*-
represent its currency (`Money::<1>` of EUR is rejected; `Money::<2>` and
`Money::<4>` of EUR are both fine). Currency is a runtime field because real
financial data is denominated at runtime; the type cannot make currency a
compile-time parameter without `generic_const_exprs` (unstable — the same
boundary ADR 0019 respected) and without fighting the runtime nature of money.

**Arithmetic, all currency- and scale-checked:**

- **Add / sub** require the same `SCALE` (compile-enforced by the type) *and* the
  same `Currency` (runtime-checked); they return `Result` because a currency
  mismatch is an error, not a panic. Same-scale, same-currency addition is exact.
- **Scalar multiply / divide** (`Money × Decimal`, `Money × integer` — e.g.
  quantity × price, or a rate applied to a balance) take an explicit
  `RoundingMode` and return `Result`, since the result may exceed `SCALE`.
  `Money × Money` is not defined — it is not money.
- **Allocation** (`split into N`, or by a weight vector) is a first-class
  operation that **preserves the total exactly**, distributing any indivisible
  remainder by a deterministic largest-remainder rule. This is the by-
  construction "no money lost in a split" guarantee.

**`round_to_minor_units(RoundingMode)`** rounds a working-precision amount to the
currency's settlement minor unit, with the rounding mode explicit. Rounding is
never implicit.

**`Currency`** is ISO 4217: a validated three-letter code with a minor-unit
lookup, backed by a `const` table (`no_std`, no I/O). The set of supported
currencies and their minor-unit digits is curated data sourced from the ISO 4217
register.

**Serialisation and display** follow `Decimal`: serde emits the amount as a
**string** plus the currency code, never a float; `Display` is a raw,
non-localised audit form (e.g. `12.3400 EUR`). Locale-aware formatting is
presentation and belongs to the product, not this type.

## Out of scope (deferred, by design)

- **FX / currency conversion.** Converting between currencies needs a rate, a
  rate *source*, and a rate *time* — all runtime/product concerns with their own
  audit implications. A conversion would consume a rate and produce `Money` of
  the target currency with explicit rounding; design it against a real consumer,
  in its own ADR. Not a `Money` method that hides a rate.
- **Locale-aware formatting / parsing** (`"€1.234,56"`). Presentation; product
  layer.
- **Sub-minor-unit pricing and high-precision rates** (fractional-cent unit
  prices, commodity/FX prices needing 5–8 dp). Those are `Decimal<S>` used
  directly, not `Money`. `Money` is for *amounts of money in a currency*; a price
  is a `Decimal`, and `quantity × price → Money` is the scalar-multiply path.

## Consequences

- Placement is `themelio-primitives` (general financial vocabulary, used beyond
  compliance, built directly on `Decimal`). Confirm the dependency direction
  before wiring; if the team prefers to treat `Currency` as regulatory taxonomy,
  `Money` could sit in `themelio-compliance` with a dependency on
  `-primitives` — but keep `Money` and `Decimal` from straddling a dependency
  edge awkwardly.
- **No compliance-matrix row for `Money` itself** — it is infrastructure. The M4
  framework thresholds that profile over it (ECSPR limits, MiFID amounts) get
  their rows then.
- **The supported-currency table is data with a review cadence.** ISO 4217 minor
  units change rarely but do (redenominations, new currencies). Treat the table
  like the regulatory citations: sourced, dated, and re-checked — a candidate for
  a review-register line so a stale minor-unit can't quietly produce wrong
  rounding.
- **Testing is proptest-first**: allocation always sums back to the original
  (the core invariant); same-currency add is associative/commutative and exact;
  cross-currency add returns `Err`, never panics or coerces; `round_to_minor_units`
  is correct at half-way boundaries per mode; serde round-trips exactly as
  string + code.
- Implemented in M5 ahead of Compass (M2) at the owner's direction. The
  rule-of-three caution still stands: the curated currency set and the
  `Money<SCALE>`-vs-fixed-scale shape remain revisitable once Compass, the first
  real consumer, exercises it — that is when use, not guesswork, settles them.

## Rejected alternatives

- **Currency as a type parameter** (`Money<Eur>`, scale derived from the currency
  type). Maximal safety, but deriving `Decimal`'s scale from a currency type
  needs `generic_const_exprs` (unstable), and it cannot represent a currency only
  known at runtime — which transaction data routinely is.
- **Raw integer minor units** (`{ minor_units: i128, currency }`). The classic
  "store cents" model — exact and simple, but it does *not* build on `Decimal`
  (ADR 0019's intent), reimplements scaling, and offers no working-precision
  headroom above the minor unit for intermediate calculation.
- **Fixed internal scale for all `Money`** (e.g. always `Decimal<4>`). One type,
  ergonomic for multi-currency code, and it builds on `Decimal` — but the `4` is
  an arbitrary baked-in precision ceiling, and it abandons the per-context
  compile-time scale that the rest of the system uses. **This is the alternative
  to revisit if the first consumer turns out to be heavily multi-currency or
  multi-scale**, where `Money<SCALE>`'s requirement that a function over "any
  money" pick or be generic over `SCALE` becomes a real tax. For the expected
  EU-enterprise case (predominantly single-currency, scale 2), `Money<SCALE>` is
  costless and strictly safer, which is why it is the decision.
```