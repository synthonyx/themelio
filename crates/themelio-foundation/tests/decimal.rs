#![cfg(feature = "primitives")]
//! Behaviour of the `Decimal` fixed-point primitive (ADR 0019).
//!
//! Not a `compliance_*`/`proptest_*` file on purpose: `Decimal` is
//! infrastructure with no compliance-matrix row, so this must stay outside the
//! matrix-sync glob.

use std::str::FromStr;

use proptest::prelude::*;
use themelio_foundation::primitives::{ArithmeticError, Decimal, ParseDecimalError, RoundingMode};

// ---- known-answer: Display ----

#[test]
fn display_renders_scale_digits() {
    assert_eq!(Decimal::<4>::from_mantissa(123_400).to_string(), "12.3400");
    assert_eq!(Decimal::<2>::from_mantissa(-50).to_string(), "-0.50");
    assert_eq!(Decimal::<2>::from_mantissa(-150).to_string(), "-1.50");
    assert_eq!(Decimal::<0>::from_mantissa(42).to_string(), "42");
    assert_eq!(Decimal::<2>::ZERO.to_string(), "0.00");
}

// ---- known-answer: FromStr (strict) ----

#[test]
fn parse_accepts_well_formed() {
    assert_eq!(
        Decimal::<2>::from_str("-5.5"),
        Ok(Decimal::<2>::from_mantissa(-550))
    );
    assert_eq!(
        Decimal::<4>::from_str("0.1"),
        Ok(Decimal::<4>::from_mantissa(1_000))
    );
    assert_eq!(
        Decimal::<2>::from_str("19.99"),
        Ok(Decimal::<2>::from_mantissa(1_999))
    );
    // fewer fractional digits than the scale pad with zeros
    assert_eq!(
        Decimal::<4>::from_str("12.3"),
        Ok(Decimal::<4>::from_mantissa(123_000))
    );
}

#[test]
fn parse_rejects_malformed() {
    assert_eq!(Decimal::<4>::from_str(""), Err(ParseDecimalError::Empty));
    assert_eq!(Decimal::<4>::from_str("-"), Err(ParseDecimalError::Empty));
    assert_eq!(
        Decimal::<4>::from_str("abc"),
        Err(ParseDecimalError::InvalidDigit)
    );
    assert_eq!(
        Decimal::<4>::from_str("12."),
        Err(ParseDecimalError::InvalidDigit)
    );
    assert_eq!(
        Decimal::<4>::from_str(".5"),
        Err(ParseDecimalError::InvalidDigit)
    );
    assert_eq!(
        Decimal::<4>::from_str("1.2.3"),
        Err(ParseDecimalError::InvalidDigit)
    );
    // more fractional digits than the scale is rejected, never silently rounded
    assert_eq!(
        Decimal::<4>::from_str("12.34567"),
        Err(ParseDecimalError::TooManyFractionalDigits)
    );
}

// ---- known-answer: rounding at the half-way boundary (rescale 1 → 0 digit) ----

fn rescaled(mantissa_tenths: i128, mode: RoundingMode) -> i128 {
    Decimal::<1>::from_mantissa(mantissa_tenths)
        .rescale::<0>(mode)
        .unwrap()
        .mantissa()
}

#[test]
fn rounding_half_even() {
    assert_eq!(rescaled(25, RoundingMode::HalfEven), 2); // 2.5 → 2 (even)
    assert_eq!(rescaled(35, RoundingMode::HalfEven), 4); // 3.5 → 4 (even)
    assert_eq!(rescaled(-25, RoundingMode::HalfEven), -2);
    assert_eq!(rescaled(-35, RoundingMode::HalfEven), -4);
}

#[test]
fn rounding_half_up_down() {
    assert_eq!(rescaled(25, RoundingMode::HalfUp), 3); // ties away from zero
    assert_eq!(rescaled(-25, RoundingMode::HalfUp), -3);
    assert_eq!(rescaled(25, RoundingMode::HalfDown), 2); // ties toward zero
    assert_eq!(rescaled(-25, RoundingMode::HalfDown), -2);
}

#[test]
fn rounding_directed() {
    assert_eq!(rescaled(29, RoundingMode::TowardZero), 2);
    assert_eq!(rescaled(-29, RoundingMode::TowardZero), -2);
    assert_eq!(rescaled(21, RoundingMode::AwayFromZero), 3);
    assert_eq!(rescaled(-21, RoundingMode::AwayFromZero), -3);
    assert_eq!(rescaled(29, RoundingMode::Floor), 2);
    assert_eq!(rescaled(-21, RoundingMode::Floor), -3);
    assert_eq!(rescaled(21, RoundingMode::Ceil), 3);
    assert_eq!(rescaled(-29, RoundingMode::Ceil), -2);
}

// ---- known-answer: mul / div / errors ----

#[test]
fn mul_and_div_round() {
    let price = Decimal::<2>::from_str("19.99").unwrap();
    let qty = Decimal::<2>::from_str("3.00").unwrap();
    let line: Decimal<2> = price.mul_round(qty, RoundingMode::HalfEven).unwrap();
    assert_eq!(line.to_string(), "59.97");

    let amount = Decimal::<2>::from_str("10.00").unwrap();
    let three = Decimal::<2>::from_str("3.00").unwrap();
    let share: Decimal<2> = amount.div_round(three, RoundingMode::HalfEven).unwrap();
    assert_eq!(share.to_string(), "3.33");
}

#[test]
fn division_by_zero_is_typed() {
    let amount = Decimal::<2>::from_str("10.00").unwrap();
    let result: Result<Decimal<2>, _> =
        amount.div_round(Decimal::<2>::ZERO, RoundingMode::HalfEven);
    assert_eq!(result, Err(ArithmeticError::DivideByZero));
}

#[test]
fn overflow_is_typed_not_panic() {
    let big = Decimal::<0>::from_mantissa(i128::MAX);
    let two = Decimal::<0>::from_mantissa(2);
    let result: Result<Decimal<0>, _> = big.mul_round(two, RoundingMode::HalfEven);
    assert_eq!(result, Err(ArithmeticError::Overflow));
    // same-scale add at the bound returns None, never wraps
    assert_eq!(big.checked_add(Decimal::<0>::from_mantissa(1)), None);
    assert_eq!(big.saturating_add(two).mantissa(), i128::MAX);
}

#[cfg(feature = "serde")]
#[test]
fn serde_is_a_string_not_a_number() {
    let value = Decimal::<2>::from_str("-12.34").unwrap();
    let json = serde_json::to_string(&value).unwrap();
    assert_eq!(json, "\"-12.34\""); // a JSON string, exact
    let back: Decimal<2> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, value);
}

#[cfg(feature = "serde")]
#[test]
fn serde_deserializes_from_a_non_borrowing_reader() {
    // `from_reader` cannot hand out a borrowed `&str`, so this exercises the
    // owned `Cow` path — a `<&str>`-only impl would fail here.
    let value = Decimal::<4>::from_str("12.3400").unwrap();
    let json = serde_json::to_vec(&value).unwrap();
    let back: Decimal<4> = serde_json::from_reader(json.as_slice()).unwrap();
    assert_eq!(back, value);
}

// ---- properties ----

proptest! {
    // Display ∘ FromStr is the identity for every representable value (except
    // i128::MIN, whose magnitude 2^127 exceeds the parseable positive range — a
    // single representational-boundary value).
    #[test]
    fn display_round_trips(mantissa in (i128::MIN + 1)..=i128::MAX) {
        let value = Decimal::<4>::from_mantissa(mantissa);
        let text = value.to_string();
        prop_assert_eq!(Decimal::<4>::from_str(&text), Ok(value));
    }

    // The parser is total: arbitrary input yields a typed error, never a panic.
    #[test]
    fn parser_is_total(s in ".*") {
        let _: Result<Decimal<4>, ParseDecimalError> = Decimal::<4>::from_str(&s);
    }

    // Same-scale addition is commutative, and `a + b - b = a`, whenever it does
    // not overflow.
    #[test]
    fn add_is_commutative_and_invertible(a in any::<i64>(), b in any::<i64>()) {
        let a = Decimal::<2>::from_mantissa(i128::from(a));
        let b = Decimal::<2>::from_mantissa(i128::from(b));
        prop_assert_eq!(a.checked_add(b), b.checked_add(a));
        let sum = a.checked_add(b).expect("i64 + i64 fits i128");
        prop_assert_eq!(sum.checked_sub(b), Some(a));
    }

    // Rescaling to a wider scale and back is the identity (widening is exact).
    #[test]
    fn widen_then_narrow_is_identity(mantissa in any::<i32>()) {
        let value = Decimal::<2>::from_mantissa(i128::from(mantissa));
        let wide: Decimal<6> = value.rescale(RoundingMode::HalfEven).unwrap();
        let back: Decimal<2> = wide.rescale(RoundingMode::HalfEven).unwrap();
        prop_assert_eq!(back, value);
    }
}
