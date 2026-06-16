#![cfg(feature = "primitives")]
//! `Money` behaviour (ADR 0020): currency safety, scalar arithmetic, rounding,
//! and the headline allocation invariant. Outside the matrix glob.

use proptest::prelude::*;
use themelio_foundation::primitives::{Currency, Decimal, Money, MoneyError, RoundingMode};

fn eur<const S: u32>(mantissa: i128) -> Money<S> {
    Money::new(Decimal::<S>::from_mantissa(mantissa), Currency::Eur).expect("scale ok for EUR")
}

// ---- construction / scale validation ----

#[test]
fn new_validates_scale_against_currency() {
    // EUR settles at 2: scale 1 under-represents it.
    assert_eq!(
        Money::<1>::new(Decimal::<1>::ZERO, Currency::Eur),
        Err(MoneyError::ScaleTooSmall)
    );
    assert!(Money::<2>::new(Decimal::<2>::ZERO, Currency::Eur).is_ok());
    assert!(Money::<4>::new(Decimal::<4>::ZERO, Currency::Eur).is_ok()); // working precision may exceed
    // JPY settles at 0: any scale is fine.
    assert!(Money::<0>::new(Decimal::<0>::ZERO, Currency::Jpy).is_ok());
    // BHD settles at 3.
    assert_eq!(
        Money::<2>::new(Decimal::<2>::ZERO, Currency::Bhd),
        Err(MoneyError::ScaleTooSmall)
    );
    assert!(Money::<3>::new(Decimal::<3>::ZERO, Currency::Bhd).is_ok());
}

// ---- currency-checked add / sub ----

#[test]
fn add_sub_same_currency_exact() {
    let a = eur::<2>(1_099); // 10.99
    let b = eur::<2>(1); // 0.01
    assert_eq!(a.checked_add(b).unwrap(), eur::<2>(1_100));
    assert_eq!(a.checked_sub(b).unwrap(), eur::<2>(1_098));
}

#[test]
fn cross_currency_is_a_typed_error_not_a_coercion() {
    let euros = eur::<2>(1_000);
    let dollars = Money::<2>::new(Decimal::<2>::from_mantissa(1_000), Currency::Usd).unwrap();
    assert_eq!(
        euros.checked_add(dollars),
        Err(MoneyError::CurrencyMismatch)
    );
    assert_eq!(
        euros.checked_sub(dollars),
        Err(MoneyError::CurrencyMismatch)
    );
}

#[test]
fn add_overflow_is_typed() {
    let big = eur::<2>(i128::MAX);
    assert_eq!(big.checked_add(eur::<2>(1)), Err(MoneyError::Overflow));
}

// ---- scalar multiply / divide ----

#[test]
fn scalar_mul_and_div() {
    // 10.00 EUR × 1.50 → 15.00 EUR
    let price = eur::<2>(1_000);
    let factor = Decimal::<2>::from_mantissa(150); // 1.50
    let total: Money<2> = price.mul_round(factor, RoundingMode::HalfEven).unwrap();
    assert_eq!(total, eur::<2>(1_500));

    // 10.00 EUR / 4 → 2.50 EUR
    let quarter: Money<2> = price
        .div_round(Decimal::<2>::from_mantissa(400), RoundingMode::HalfEven)
        .unwrap();
    assert_eq!(quarter, eur::<2>(250));

    // divide by zero is typed
    let result: Result<Money<2>, _> = price.div_round(Decimal::<2>::ZERO, RoundingMode::HalfEven);
    assert_eq!(result, Err(MoneyError::DivideByZero));
}

// ---- round to minor units ----

#[test]
fn round_to_minor_units_snaps_to_currency_grid() {
    // 12.3456 EUR (working scale 4) → 12.3500 (rounded to 2 minor units, kept at 4)
    let amount = eur::<4>(123_456);
    let rounded = amount.round_to_minor_units(RoundingMode::HalfEven).unwrap();
    assert_eq!(rounded, eur::<4>(123_500));
    // a JPY amount (0 minor units) rounds to a whole unit
    let yen = Money::<2>::new(Decimal::<2>::from_mantissa(150), Currency::Jpy).unwrap(); // 1.50
    let rounded_yen = yen.round_to_minor_units(RoundingMode::HalfEven).unwrap();
    assert_eq!(rounded_yen.amount().mantissa(), 200); // 2.00 (1.50 → 2 to even)
}

// ---- display ----

#[test]
fn display_is_amount_then_code() {
    assert_eq!(eur::<4>(123_400).to_string(), "12.3400 EUR");
    assert_eq!(eur::<2>(-550).to_string(), "-5.50 EUR");
}

// ---- allocation: known answers ----

fn mantissas<const S: u32>(parts: &[Money<S>]) -> Vec<i128> {
    parts.iter().map(|m| m.amount().mantissa()).collect()
}

#[test]
fn allocate_equal_distributes_remainder() {
    // 10.00 / 3 → 3.34, 3.33, 3.33
    assert_eq!(
        mantissas(&eur::<2>(1_000).allocate(3).unwrap()),
        [334, 333, 333]
    );
    // negative sums back too
    assert_eq!(
        mantissas(&eur::<2>(-1_000).allocate(3).unwrap()),
        [-334, -333, -333]
    );
    // zero parts is rejected
    assert_eq!(
        eur::<2>(1_000).allocate(0),
        Err(MoneyError::InvalidAllocation)
    );
}

#[test]
fn allocate_weighted_known_answers() {
    assert_eq!(
        mantissas(&eur::<2>(1_000).allocate_weighted(&[2, 1, 1]).unwrap()),
        [500, 250, 250]
    );
    // equal weights match equal allocation
    assert_eq!(
        mantissas(&eur::<2>(1_000).allocate_weighted(&[1, 1, 1]).unwrap()),
        [334, 333, 333]
    );
    assert_eq!(
        eur::<2>(1_000).allocate_weighted(&[]),
        Err(MoneyError::InvalidAllocation)
    );
    assert_eq!(
        eur::<2>(1_000).allocate_weighted(&[0, 0]),
        Err(MoneyError::InvalidAllocation)
    );
}

// ---- serde ----

#[cfg(feature = "serde")]
#[test]
fn serde_round_trips_as_string_and_code() {
    let value = eur::<2>(-1_234); // -12.34 EUR
    let json = serde_json::to_string(&value).unwrap();
    assert_eq!(json, r#"{"amount":"-12.34","currency":"EUR"}"#);
    let back: Money<2> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, value);
}

#[cfg(feature = "serde")]
#[test]
fn serde_rejects_a_bad_scale_on_deserialize() {
    // A valid Decimal<1> amount, but EUR needs scale ≥ 2 — Money::new rejects it,
    // surfaced as a deserialize error.
    let json = r#"{"amount":"1.2","currency":"EUR"}"#;
    let result: Result<Money<1>, _> = serde_json::from_str(json);
    assert!(result.is_err());
}

// ---- allocation: the headline invariant (sum back to the original, exactly) ----

proptest! {
    #[test]
    fn allocate_sums_back_to_original(mantissa in any::<i64>(), parts in 1usize..=64) {
        let money = eur::<2>(i128::from(mantissa));
        let shares = money.allocate(parts).expect("equal allocation always succeeds");
        prop_assert_eq!(shares.len(), parts);
        let sum = shares
            .iter()
            .try_fold(Money::<2>::zero(Currency::Eur).unwrap(), |acc, &s| acc.checked_add(s))
            .expect("parts sum within range");
        prop_assert_eq!(sum, money);
    }

    #[test]
    fn allocate_weighted_sums_back_to_original(
        mantissa in any::<i32>(),
        weights in prop::collection::vec(1u64..=1_000, 1..=16),
    ) {
        let money = eur::<2>(i128::from(mantissa));
        // Only assert the invariant on success (huge weight·amount can overflow → Err).
        if let Ok(shares) = money.allocate_weighted(&weights) {
            prop_assert_eq!(shares.len(), weights.len());
            let sum = shares
                .iter()
                .try_fold(Money::<2>::zero(Currency::Eur).unwrap(), |acc, &s| acc.checked_add(s))
                .expect("parts sum within range");
            prop_assert_eq!(sum, money);
        }
    }
}
