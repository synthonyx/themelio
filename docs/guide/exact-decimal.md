# Exact decimal arithmetic

A monetary amount, a regulatory threshold, an interest rate, a funding ratio —
these are fractional quantities a regulation cares about *exactly*. Just as the
spine never hands you a bare timestamp (you read a [`TrustedInstant`](trusted-time.md)
that carries its own divergence bound), it never hands you a bare `f64` for a
fractional quantity. The numeric primitive is
`themelio_foundation::primitives::Decimal` (behind the foundation's `primitives`
feature), and it is exact on purpose.

## Why not float

`f64` cannot represent `0.10`. Neither can binary fixed-point — the `fixed`
crate's `I64F64`, Q-notation, anything that scales by a power of two — because
the inexactness is in the *base*, not the precision. The decimal `0.10` is not a
finite sum of negative powers of two, so it rounds the moment you write it, and
the error compounds across every operation that follows. For a value a regulator
will later check against a threshold, or sum into a balance, or report, that is
not a rounding quirk; it is a correctness-and-audit defect. It is the same class
of hazard the workspace's safe-math lint (`arithmetic_side_effects = deny`)
exists to prevent — a wrong number produced silently.

The fix is to scale by ten instead of two. `Decimal<const SCALE: u32>` is a
signed `i128` mantissa read as `mantissa × 10^(-SCALE)`:

```rust
pub struct Decimal<const SCALE: u32>(i128);   // safe-math only; no `impl Add`
```

So `Decimal<2>` holding a mantissa of `1050` *is* exactly `10.50`, with no
representation error to accumulate. This is the COBOL `PIC 9(n)V9(m)` model:
bounded range, fixed scale, base-ten-exact arithmetic, declared rounding. The
bargain is deliberate — you give up arbitrary precision (which money never
needs) and get a small, `Copy`, dependency-free type the spine can hold and the
EOS kernel can tolerate.

## Scale lives in the type

The scale is a const generic, so it is part of the type. `Decimal<2>` and
`Decimal<4>` are *different types*, and the compiler enforces it:

```rust
use themelio_foundation::primitives::Decimal;

let price: Decimal<2> = "10.50".parse()?;
let qty:   Decimal<2> = "3.00".parse()?;

let total = price.checked_add(qty)?;   // Decimal<2> + Decimal<2> → Decimal<2>, exact

let rate: Decimal<4> = "0.0825".parse()?;
// price.checked_add(rate)              // compile error: scale mismatch
```

Addition, subtraction, and comparison are defined only between identical scales,
which is why they are **exact and lossless** — no two values at the same scale
can need rounding to be added. The common case, the one you reach for most, is
the one that cannot go wrong. A scale mismatch is not a runtime surprise; it does
not type-check. This is the same type-state discipline the spine uses elsewhere
(the lifecycle and verification-ordering states), applied to a number.

Because the spine forbids bare arithmetic operators, there is no `impl Add` that
could panic or wrap. You use the safe-math methods explicitly:

```rust
let a: Decimal<2> = "9999.99".parse()?;
let b: Decimal<2> = "0.02".parse()?;

a.checked_add(b);      // Option/Result at the i128 bounds — never panics, never wraps
a.saturating_add(b);   // clamps at the bounds instead
```

## Lossy operations declare their rounding

Multiplication, division, and rescaling *can* lose precision or overflow, so they
do not hide behind an operator. They take an explicit output scale and an explicit
`RoundingMode`, and they return `Result`:

```rust
use themelio_foundation::primitives::{Decimal, RoundingMode};

let price: Decimal<2> = "10.50".parse()?;
let rate:  Decimal<4> = "0.0825".parse()?;

// price × rate, rounded to 2 dp with banker's rounding:
let tax: Decimal<2> = price.mul_round(rate, RoundingMode::HalfEven)?;
```

This is not ceremony. The two questions a regulator asks about any calculation
are *what precision did you keep* and *how did you round* — and here both are
arguments at the call site, not assumptions buried in an operator. The seven
modes cover the cases that come up:

```rust
pub enum RoundingMode {
    HalfEven,      // banker's rounding — the recommended default; no cumulative bias
    HalfUp, HalfDown,
    TowardZero, AwayFromZero,
    Floor, Ceil,
}
```

`HalfEven` is what you want for monetary and regulatory use, because rounding
half-to-even avoids the upward drift that `HalfUp` accumulates over many rows.
But no lossy operation applies a hidden default — you always pass the mode, so
the rounding decision is always on the record.

## Text and serialisation stay exact

`Display` and `FromStr` round-trip exact decimal strings, and `FromStr` is
*strict*: it rejects more fractional digits than the scale rather than silently
rounding them away, and it rejects non-numeric input.

```rust
let d: Decimal<4> = "12.3400".parse()?;
assert_eq!(d.to_string(), "12.3400");

"12.34567".parse::<Decimal<4>>();   // Err — five fractional digits, scale is four
```

If you genuinely want to parse-and-round, do it explicitly with a rounding
operation; strictness at the boundary is what stops a value quietly losing
precision on the way in.

Serde support is behind the optional, default-off `serde` feature (the same
posture as the rest of the spine). When enabled, a `Decimal` serialises as a
**string**, never a JSON number — so its exactness survives a round-trip through
a float-y format that would otherwise reparse `10.50` as a binary double.

## Money is a profile over `Decimal`

`Decimal` is deliberately *just a number*. There is no currency in it, no ISO
4217, no per-currency natural scale (JPY 0, most 2, BHD 3). That is not an
omission — it is the [primitives-that-profile-over-frameworks](philosophy.md)
rule applied to numbers. The exact-decimal arithmetic is foundational and reused
by rates, ratios, quantities, and percentages, none of which are money. So when
you actually have *money* — an amount denominated in a currency — you reach for
`Money`, a profile built one level up on the same `Decimal` foundation:

```rust
pub struct Money<const SCALE: u32> { /* a Decimal<SCALE> amount + a Currency */ }
```

A `Money<SCALE>` is a `Decimal<SCALE>` working-precision amount carrying a
runtime ISO-4217 [`Currency`](#currency). Everything you learned above about
`Decimal` — base-ten-exactness, type-level scale, explicit rounding — still
holds; `Money` adds the three things a currency amount must guarantee that a
bare number cannot.

### Three guarantees, by construction

**Currencies cannot be silently mixed.** Adding or subtracting two `Money`
values of different currencies is a typed error, never a coercion to one side or
a phantom conversion. There is no implicit FX inside an arithmetic operator —
that would be a wrong number produced silently, the exact hazard this whole
chapter exists to prevent.

```rust
use themelio_foundation::primitives::{Money, Currency};

let a = Money::<2>::new("10.00".parse()?, Currency::Eur)?;
let b = Money::<2>::new("5.00".parse()?,  Currency::Eur)?;
let usd = Money::<2>::new("5.00".parse()?, Currency::Usd)?;

let sum = a.checked_add(b)?;        // Ok — same currency, exact (same-scale Decimal add)
a.checked_add(usd);                 // Err(MoneyError::CurrencyMismatch) — never a coercion
```

**The currency cannot be dropped.** There is no operation that turns a `Money`
back into a bare amount-without-currency by accident; the tag travels with the
value through every arithmetic step and out through `Display` and serde.

**A split cannot create or destroy money.** `allocate` (into equal parts) and
`allocate_weighted` (by a weight vector) distribute an amount so the parts sum
back to the original *exactly* — no penny appears or vanishes at the boundary.
They use largest-remainder distribution: the rounding residue is handed out one
minor unit at a time to the parts with the largest remainders, so the total is
conserved rather than each part being rounded independently (which would not sum
back).

```rust
let pot = Money::<2>::new("10.00".parse()?, Currency::Eur)?;
let parts = pot.allocate(3)?;       // [3.34, 3.33, 3.33] EUR — sums back to 10.00 exactly
```

This is the same "no value lost silently" discipline as `Decimal`'s strict
parsing and explicit rounding, applied to the one operation — splitting a bill —
where naive rounding most often leaks a cent.

### Scalar arithmetic, never `Money × Money`

You scale money by a *number*, not by other money. `mul_round` and `div_round`
take a `Decimal` and a `RoundingMode` — a quantity times a unit price, a balance
times a rate — and they make the rounding explicit exactly as `Decimal` does:

```rust
let unit_price = Money::<4>::new("1.2500".parse()?, Currency::Eur)?;
let qty: Decimal<4> = "3.0000".parse()?;
let line = unit_price.mul_round(qty, RoundingMode::HalfEven)?;   // Money × Decimal → Money
```

There is deliberately no `Money × Money`: multiplying two amounts is not a
meaningful monetary operation (it yields currency-squared). When you need the
total of a priced quantity, the price is a `Decimal` and `quantity × price`
produces the `Money` — see *amounts vs prices* below.

### Working precision vs the minor unit

A currency has a *minor unit* — the smallest denomination it is actually issued
in: EUR and USD are 2 (cents), JPY is 0, BHD is 3 (fils). `Money`'s `SCALE` is
its **working precision**, and construction validates `SCALE ≥
currency.minor_units()`. You may carry *more* precision than the minor unit
(a four-dp EUR amount mid-calculation is fine, even encouraged), but you may not
carry *less* — `Money::<1>` of EUR is rejected, because a tenth-of-a-euro scale
cannot represent a cent.

```rust
Money::<4>::new("12.3456".parse()?, Currency::Eur)?;   // Ok — 4 dp working precision over 2-dp EUR
Money::<1>::new("12.3".parse()?,    Currency::Eur)?;   // Err — SCALE 1 < EUR minor units (2)
```

When you are ready to settle to a payable amount, `round_to_minor_units` brings
the working amount down to the currency's natural scale — again with an explicit
`RoundingMode`, so the settlement rounding is on the record like every other
lossy step in this chapter.

### Amounts vs prices: which type for which thing

The distinction worth internalising: **an amount is a `Money`; a price is a
`Decimal`.** A price (per unit, per share, per kWh) is a pure ratio that may need
finer precision than any currency's minor unit, so it is *not* money — it is a
`Decimal`. Multiply a quantity by a price and you *get* money. Sub-minor-unit
pricing therefore lives entirely on the `Decimal` side; `Money` only ever holds
a settled-or-settling amount in a currency.

This is also the line where the deferred scope sits. `Money` is intentionally not
trying to be a whole financial library: **FX/conversion, locale-aware formatting,
and sub-minor-unit pricing are out of scope.** Conversion between currencies
needs a rate source and a policy that belong in the consuming product, not in a
spine primitive; locale formatting is a presentation concern; and pricing is
`Decimal`'s job. `Money` does the one thing the spine must do exactly —
denominate and conserve an amount.

### Currency

`Currency` is a curated, `#[non_exhaustive]` ISO-4217 enum (scales 0, 2, and 3).
It exposes `code()` (the three-letter code), `minor_units()` (the scale the
amount settles to), and `from_code(&str)` for parsing. It is `#[non_exhaustive]`
because the set of currencies grows over time and adding one must not be a
breaking change.

### Text and serialisation

`Money`'s `Display` is the amount at its working precision followed by the code —
`"12.3400 EUR"` — so the currency is never lost in text either. The optional,
default-off `serde` feature (the same posture as `Decimal`) serialises a `Money`
as `{ "amount": "<string>", "currency": "<code>" }` — the amount is a **string**,
never a JSON number, so exactness survives a round-trip through a float-y format,
exactly as for a bare `Decimal`.

The reasoning behind the `Decimal` foundation — why decimal and not float or
bigint, why the scale is type-level, why mul/div take an explicit output scale
(and why that keeps the type on stable Rust) — is recorded in
[ADR 0019](../adr/0019-decimal-fixed-point-primitive.md). The currency-tagged
`Money` layer above it — the three by-construction guarantees, the
working-precision-≥-minor-units rule, and the deferred FX/formatting/pricing
scope — is [ADR 0020](../adr/0020-money-type.md).
