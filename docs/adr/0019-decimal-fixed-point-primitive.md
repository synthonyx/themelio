# ADR 0019 — Decimal fixed-point as a spine numeric primitive

- Status: Accepted
- Date: 2026-06-09

## Context

Several v1 obligations need **exact** arithmetic on fractional quantities:
monetary amounts (MiFID II thresholds, ECSPR investment limits, PSD2 amounts),
rates, ratios, and percentages. The spine has no numeric primitive for this
today — trusted time uses `WallClock(i128)`, but there is nothing for "an exact
fractional quantity."

Floating point is disqualified outright. `f64` cannot represent `0.10` exactly,
errors accumulate across operations, and a regulatory threshold or monetary
amount computed in float is a correctness-and-audit defect, not a rounding
quirk — the same class of hazard the safe-math `arithmetic_side_effects = deny`
lint exists to prevent.

The two general escape hatches both fail in this context:

- **Arbitrary-precision integers (bigint).** Bigint solves *arbitrary
  precision* — the wrong half of the problem. Money does not need unbounded
  digits; it needs *exact decimal arithmetic at a fixed, declared scale*. Bigint
  gives the expensive half (heap-allocated, non-`Copy` digit vectors) while
  still leaving scale-tracking to be bolted on by hand, and the capable bigint
  crates cannot live in a dependency-free `no_std` spine.
- **Binary fixed-point** (the `fixed` crate, Q-notation, `I64F64`, …). This is
  the trap, because it looks like the answer and is not: binary fixed-point
  scales by a power of *two*, so it has the *same* decimal inexactness as float
  — `0.10` is still unrepresentable. It relocates the problem, it does not solve
  it.

Pulling a third-party decimal crate (`rust_decimal`, `bigdecimal`) is also out:
both add dependencies the spine forbids, and both are heavier than the bounded,
fixed-scale need.

The model that fits is COBOL's `PIC 9(n)V9(m)`: a **bounded, fixed-scale, exact
decimal** with declared rounding. "Exactly this many digits, base-ten exact
arithmetic, an explicit rounding decision" is precisely what money and
thresholds are — and accepting a bounded range rather than arbitrary precision
is the deliberate bargain that makes the type small, `Copy`, and spine-clean.

The need is broader than money — rates, ratios, quantities, and percentages
want the same exact-decimal arithmetic — so the primitive is a **general
numeric type**, and money is a profile built on top of it (see Consequences),
not the primitive itself.

## Decision

Add a decimal fixed-point numeric primitive to **`themelio-primitives`**:
`no_std`, dependency-free, `Copy`, `forbid(unsafe_code)`, safe-math.

**Representation.** A signed integer mantissa scaled by a power of ten:
value = `mantissa × 10^(-SCALE)`, backed by `i128`. `i128` is consistent with
`WallClock` and, at SCALE = 4, spans ±1.7×10³⁴ with four fractional digits —
every real monetary amount with room to spare. Signed, because amounts can be
negative (refunds, adjustments, balances).

**Scale is type-level.** The type carries its scale as a const generic —
`Decimal<const SCALE: u32>` — so a scale mismatch is a *compile error*, the same
type-state discipline used elsewhere in the spine. Addition, subtraction, and
comparison are defined only between identical scales and are therefore **exact
and lossless** (the common case needs no rounding).

**Lossy operations are explicit.** Multiplication and division take an explicit
output scale and an explicit `RoundingMode`, and return `Result` (they can lose
precision or overflow `i128`):

```rust
fn mul_round<const OUT: u32>(self, rhs: Decimal<R>, mode: RoundingMode)
    -> Result<Decimal<OUT>, ArithmeticError>;
```

This deliberately avoids needing scale arithmetic in the *type* (which would
require the unstable `generic_const_exprs`), keeping the primitive on stable
Rust at MSRV 1.86. It also has a compliance virtue: the two things a regulator
asks about a calculation — its precision and its rounding — are forced to the
surface as explicit arguments rather than buried in an operator.

**Rounding is declared, never defaulted silently.**

```rust
pub enum RoundingMode { HalfEven, HalfUp, HalfDown, TowardZero, AwayFromZero, Floor, Ceil }
```

`HalfEven` (banker's rounding) is the recommended default for monetary and
regulatory use because it avoids cumulative bias, but no lossy operation applies
a hidden default — the mode is always passed. Auditable, declared rounding is
half of why the COBOL model is sound.

**Safe-math throughout.** No bare `+ - * /` (the `arithmetic_side_effects` lint
forbids it). Same-scale add/sub expose `checked_*` (return `Option`/`Result` at
the `i128` bounds) and `saturating_*` variants; no `impl Add`/`Mul` that could
panic or silently wrap.

**Exact textual and serialised forms.** `Display`/`FromStr` round-trip exact
decimal strings (`"12.3400"` ⇄ `Decimal<4>`); `FromStr` is strict (rejects more
fractional digits than the scale, and non-numeric input) rather than silently
rounding — a separate explicit parse-with-rounding may be added later. Serde
serialises as a **string**, never a JSON number, so exactness survives a
round-trip through float-y formats.

## Consequences

- **Money is a separate layer, not part of this primitive.** `Money { amount:
  Decimal<S>, currency }` and currency semantics (ISO 4217, per-currency natural
  scale — JPY 0, most 2, BHD 3) are a profile built on the primitive, living
  closer to `themelio-compliance` or the product layer. That layer gets its own
  ADR when M2 (Compass) or M4 (MiFID/ECSPR thresholds) needs it; per the
  primitives-that-profile rule, the number is foundational and the currency
  semantics are one level up. Keeping currency out of the base type is what
  makes the type reusable for rates, ratios, and quantities.
- **Placement is `themelio-primitives`.** It is a pure building block, not
  Config/compliance vocabulary. Confirm the dependency direction before wiring:
  if a `themelio-compliance` threshold type later embeds an amount and
  `-compliance` depends on `-primitives`, that is fine; do not introduce an
  arrangement where `-foundation` must depend on `-primitives` in a way that
  inverts the spine's internal order.
- **No compliance-matrix row for the primitive itself** — it is infrastructure,
  not a regulation→primitive mapping. The M4 framework thresholds that profile
  over it (MiFID/ECSPR monetary limits) get their rows then.
- **Testing is proptest-first**, where a numeric type's edge cases hide:
  string round-trip (`parse ∘ format = id` for valid inputs; strict rejection of
  over-scale/non-numeric); arithmetic laws (same-scale add is associative and
  commutative; `a + b - b = a`); rounding correctness at half-way boundaries for
  each `RoundingMode` against known-answer cases; no-panic/no-silent-overflow
  (checked ops return `None`/`Err` at the `i128` bounds); serde string
  round-trip exactness.
- **MSRV note.** The const-generic scale (`<const SCALE: u32>`) is stable; the
  decision to make mul/div take an explicit output scale exists specifically so
  the type does not require `generic_const_exprs`. If that feature ever
  stabilises, scale-tracking-through-multiplication could be revisited via a
  superseding ADR — it is not needed now.

## Rejected alternatives

- **`f64` / `f32`** — inexact decimal; cumulative error; a compliance defect for
  money and thresholds.
- **Arbitrary-precision integers (bigint)** — solves arbitrary precision, not
  fixed-scale exactness; heap, non-`Copy`; cannot be dependency-free `no_std`.
- **Binary fixed-point (`fixed` crate, Q-notation)** — base-two scaling carries
  the same decimal inexactness as float; `0.10` is still unrepresentable.
- **Third-party decimal crates (`rust_decimal`, `bigdecimal`)** — add
  dependencies the spine forbids and exceed the bounded, fixed-scale need.
- **Runtime (value-carried) scale instead of type-level** — flexible, but
  demotes scale mismatches from compile errors to runtime errors or silent
  rescales, surrendering the compile-time guarantee that is the point.

## One open naming choice for the owner

This ADR names the type `Decimal<const SCALE: u32>` rather than `Fixed<…>`,
deliberately: "Fixed" reads as binary fixed-point to a Rust developer (the
`fixed` crate), which is precisely the misreading this primitive must avoid, so
`Decimal` signals base-ten exactness. If you prefer the "fixed number type"
framing, `FixedDecimal<…>` keeps both senses. This is the one call worth making
consciously before implementation; the rest of the design is independent of the
name.

**Resolved (2026-06-09): `Decimal<const SCALE: u32>`** — implemented in
`themelio-primitives` as `Decimal`, `RoundingMode`, `ArithmeticError`, and
`ParseDecimalError`.