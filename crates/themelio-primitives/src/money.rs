//! Currency-tagged monetary amounts (ADR 0020).
//!
//! [`Money<SCALE>`] pairs a [`Decimal<SCALE>`] working-precision amount with a
//! runtime [`Currency`]. It is its own type so three guarantees hold *by
//! construction*: currencies cannot be silently mixed (add/sub of different
//! currencies is an `Err`, never a coercion), the currency cannot be dropped
//! (it travels with the amount), and a split cannot create or destroy money
//! ([`allocate`](Money::allocate) sums back to the original exactly).
//!
//! `SCALE` is the *working* precision and must be ≥ the currency's minor-unit
//! scale (so a value can never under-represent its currency); it may exceed it
//! (carry EUR at scale 4, settle at 2). Money × Money is undefined (it is not
//! money); a price is a [`Decimal`], and `quantity × price → Money` is the
//! scalar-multiply path. FX/conversion and locale formatting are out of scope
//! (ADR 0020).

use alloc::vec::Vec;
use core::fmt;

use crate::currency::Currency;
use crate::decimal::{ArithmeticError, Decimal, RoundingMode};

/// A monetary amount in a currency: a [`Decimal<SCALE>`] working-precision
/// amount tagged with a runtime [`Currency`]. See the module docs and ADR 0020.
///
/// No `Ord`: a total order across currencies is meaningless. Equality requires
/// the same amount **and** currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Money<const SCALE: u32> {
    amount: Decimal<SCALE>,
    currency: Currency,
}

impl<const SCALE: u32> Money<SCALE> {
    /// Tag `amount` with `currency`.
    ///
    /// # Errors
    /// [`MoneyError::ScaleTooSmall`] if `SCALE` is below the currency's
    /// minor-unit scale (e.g. `Money::<1>` of EUR, which settles at 2).
    pub fn new(amount: Decimal<SCALE>, currency: Currency) -> Result<Self, MoneyError> {
        if SCALE < currency.minor_units() {
            return Err(MoneyError::ScaleTooSmall);
        }
        Ok(Self { amount, currency })
    }

    /// Zero in `currency` (subject to the same scale validation as [`new`](Self::new)).
    ///
    /// # Errors
    /// [`MoneyError::ScaleTooSmall`] — see [`new`](Self::new).
    pub fn zero(currency: Currency) -> Result<Self, MoneyError> {
        Self::new(Decimal::ZERO, currency)
    }

    /// The working-precision amount.
    #[must_use]
    pub const fn amount(self) -> Decimal<SCALE> {
        self.amount
    }

    /// The currency.
    #[must_use]
    pub const fn currency(self) -> Currency {
        self.currency
    }

    /// Add same-scale, same-currency money — exact.
    ///
    /// # Errors
    /// [`MoneyError::CurrencyMismatch`] if the currencies differ;
    /// [`MoneyError::Overflow`] at the `i128` bound.
    pub fn checked_add(self, rhs: Self) -> Result<Self, MoneyError> {
        if self.currency != rhs.currency {
            return Err(MoneyError::CurrencyMismatch);
        }
        let amount = self
            .amount
            .checked_add(rhs.amount)
            .ok_or(MoneyError::Overflow)?;
        Ok(Self {
            amount,
            currency: self.currency,
        })
    }

    /// Subtract same-scale, same-currency money — exact.
    ///
    /// # Errors
    /// [`MoneyError::CurrencyMismatch`] / [`MoneyError::Overflow`].
    pub fn checked_sub(self, rhs: Self) -> Result<Self, MoneyError> {
        if self.currency != rhs.currency {
            return Err(MoneyError::CurrencyMismatch);
        }
        let amount = self
            .amount
            .checked_sub(rhs.amount)
            .ok_or(MoneyError::Overflow)?;
        Ok(Self {
            amount,
            currency: self.currency,
        })
    }

    /// Multiply by a scalar [`Decimal`] (e.g. a quantity or a rate), producing
    /// money at output scale `OUT` in the same currency, with explicit rounding.
    ///
    /// # Errors
    /// [`MoneyError::Overflow`]; [`MoneyError::ScaleTooSmall`] if `OUT` is below
    /// the currency's minor units.
    pub fn mul_round<const F: u32, const OUT: u32>(
        self,
        factor: Decimal<F>,
        mode: RoundingMode,
    ) -> Result<Money<OUT>, MoneyError> {
        let amount = self.amount.mul_round::<F, OUT>(factor, mode)?;
        Money::<OUT>::new(amount, self.currency)
    }

    /// Divide by a scalar [`Decimal`], producing money at output scale `OUT` in
    /// the same currency, with explicit rounding.
    ///
    /// # Errors
    /// [`MoneyError::DivideByZero`]; [`MoneyError::Overflow`];
    /// [`MoneyError::ScaleTooSmall`] if `OUT` is below the currency's minor units.
    pub fn div_round<const F: u32, const OUT: u32>(
        self,
        divisor: Decimal<F>,
        mode: RoundingMode,
    ) -> Result<Money<OUT>, MoneyError> {
        let amount = self.amount.div_round::<F, OUT>(divisor, mode)?;
        Money::<OUT>::new(amount, self.currency)
    }

    /// Round the amount to the currency's settlement minor units (keeping the
    /// working `SCALE` type — the value is snapped to the minor-unit grid).
    ///
    /// # Errors
    /// [`MoneyError::Overflow`].
    pub fn round_to_minor_units(self, mode: RoundingMode) -> Result<Self, MoneyError> {
        let amount = self
            .amount
            .round_to_scale(self.currency.minor_units(), mode)?;
        Ok(Self {
            amount,
            currency: self.currency,
        })
    }

    /// Split into `parts` shares that **sum back to the original exactly**, the
    /// indivisible remainder distributed one minor unit at a time to the leading
    /// shares (a deterministic largest-remainder rule).
    ///
    /// # Errors
    /// [`MoneyError::InvalidAllocation`] if `parts` is zero;
    /// [`MoneyError::Overflow`] at the `i128` bound.
    pub fn allocate(self, parts: usize) -> Result<Vec<Self>, MoneyError> {
        let divisor = i128::try_from(parts)
            .ok()
            .filter(|n| *n > 0)
            .ok_or(MoneyError::InvalidAllocation)?;
        let total = self.amount.mantissa();
        let base = total
            .checked_div(divisor)
            .ok_or(MoneyError::InvalidAllocation)?;
        let remainder = total
            .checked_rem(divisor)
            .ok_or(MoneyError::InvalidAllocation)?;
        let sign: i128 = if total < 0 { -1 } else { 1 };
        // |remainder| < parts shares each take one extra minor unit in `sign`.
        let extra = remainder.unsigned_abs();
        let mut shares = Vec::with_capacity(parts);
        for index in 0..parts {
            let bump = if (index as u128) < extra { sign } else { 0 };
            let mantissa = base.checked_add(bump).ok_or(MoneyError::Overflow)?;
            shares.push(Self {
                amount: Decimal::from_mantissa(mantissa),
                currency: self.currency,
            });
        }
        Ok(shares)
    }

    /// Split by integer `weights` (largest-remainder), summing back to the
    /// original exactly. Individual zero weights are allowed (they receive a
    /// zero share and are never bumped); only an empty or all-zero `weights` is
    /// rejected.
    ///
    /// # Errors
    /// [`MoneyError::InvalidAllocation`] if `weights` is empty or sums to zero;
    /// [`MoneyError::Overflow`] at the `i128` bound.
    pub fn allocate_weighted(self, weights: &[u64]) -> Result<Vec<Self>, MoneyError> {
        if weights.is_empty() {
            return Err(MoneyError::InvalidAllocation);
        }
        let mut total_weight: i128 = 0;
        for &weight in weights {
            total_weight = total_weight
                .checked_add(i128::from(weight))
                .ok_or(MoneyError::Overflow)?;
        }
        if total_weight <= 0 {
            return Err(MoneyError::InvalidAllocation);
        }
        let total = self.amount.mantissa();
        let sign: i128 = if total < 0 { -1 } else { 1 };
        let mut floors: Vec<i128> = Vec::with_capacity(weights.len());
        let mut remainders: Vec<u128> = Vec::with_capacity(weights.len());
        let mut allocated: i128 = 0;
        for &weight in weights {
            let scaled = total
                .checked_mul(i128::from(weight))
                .ok_or(MoneyError::Overflow)?;
            let floor = scaled
                .checked_div(total_weight)
                .ok_or(MoneyError::InvalidAllocation)?;
            let remainder = scaled
                .checked_rem(total_weight)
                .ok_or(MoneyError::InvalidAllocation)?;
            allocated = allocated.checked_add(floor).ok_or(MoneyError::Overflow)?;
            floors.push(floor);
            remainders.push(remainder.unsigned_abs());
        }
        // The leftover (|leftover| < weights.len(), in `sign`) goes to the shares
        // with the largest fractional remainder (ties → lower index).
        let leftover = total.checked_sub(allocated).ok_or(MoneyError::Overflow)?;
        let leftover_count =
            usize::try_from(leftover.unsigned_abs()).map_err(|_| MoneyError::Overflow)?;
        let mut order: Vec<usize> = (0..weights.len()).collect();
        order.sort_unstable_by(|&a, &b| remainders[b].cmp(&remainders[a]).then(a.cmp(&b)));
        for &index in order.iter().take(leftover_count) {
            floors[index] = floors[index]
                .checked_add(sign)
                .ok_or(MoneyError::Overflow)?;
        }
        let mut shares = Vec::with_capacity(weights.len());
        for mantissa in floors {
            shares.push(Self {
                amount: Decimal::from_mantissa(mantissa),
                currency: self.currency,
            });
        }
        Ok(shares)
    }
}

impl<const SCALE: u32> fmt::Display for Money<SCALE> {
    /// A raw, non-localised audit form: `"12.3400 EUR"`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.amount, self.currency.code())
    }
}

/// Why a [`Money`] operation failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MoneyError {
    /// An arithmetic operation mixed two different currencies.
    CurrencyMismatch,
    /// `SCALE` is below the currency's minor-unit scale.
    ScaleTooSmall,
    /// The result (or an intermediate) exceeded the `i128` range.
    Overflow,
    /// Division by zero.
    DivideByZero,
    /// An allocation into zero parts, or by empty / all-zero weights.
    InvalidAllocation,
    /// An underlying [`Decimal`] arithmetic error not otherwise classified.
    Arithmetic,
}

impl fmt::Display for MoneyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoneyError::CurrencyMismatch => f.write_str("currency mismatch"),
            MoneyError::ScaleTooSmall => f.write_str("scale below the currency's minor units"),
            MoneyError::Overflow => f.write_str("monetary arithmetic overflow"),
            MoneyError::DivideByZero => f.write_str("monetary division by zero"),
            MoneyError::InvalidAllocation => f.write_str("invalid allocation"),
            MoneyError::Arithmetic => f.write_str("arithmetic error"),
        }
    }
}

impl core::error::Error for MoneyError {}

impl From<ArithmeticError> for MoneyError {
    fn from(error: ArithmeticError) -> Self {
        // Exhaustive (same-crate) on purpose: a future `ArithmeticError` variant
        // breaks this match at compile time, forcing an explicit mapping (likely
        // the reserved `MoneyError::Arithmetic`) rather than a silent rebadge.
        match error {
            ArithmeticError::Overflow => MoneyError::Overflow,
            ArithmeticError::DivideByZero => MoneyError::DivideByZero,
        }
    }
}

#[cfg(feature = "serde")]
#[derive(serde::Serialize, serde::Deserialize)]
struct MoneyRepr<const SCALE: u32> {
    amount: Decimal<SCALE>,
    currency: Currency,
}

#[cfg(feature = "serde")]
impl<const SCALE: u32> serde::Serialize for Money<SCALE> {
    /// Serialises as `{ "amount": "<decimal string>", "currency": "<code>" }` —
    /// the amount is a string (never a float), so exactness survives.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        MoneyRepr::<SCALE> {
            amount: self.amount,
            currency: self.currency,
        }
        .serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de, const SCALE: u32> serde::Deserialize<'de> for Money<SCALE> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let repr = MoneyRepr::<SCALE>::deserialize(deserializer)?;
        // Re-validate the scale on the way in (a bad scale is a deserialize error).
        Money::new(repr.amount, repr.currency).map_err(serde::de::Error::custom)
    }
}
