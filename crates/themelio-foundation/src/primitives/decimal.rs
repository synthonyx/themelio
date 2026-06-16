//! Exact decimal fixed-point arithmetic (ADR 0019).
//!
//! [`Decimal<SCALE>`] is a signed `i128` mantissa interpreted as
//! `mantissa × 10^(-SCALE)` — a bounded, fixed-scale, base-ten-*exact* number,
//! the COBOL `PIC 9(n)V9(m)` model. It exists because monetary amounts,
//! thresholds, rates and ratios need exact decimal arithmetic: `f64` and binary
//! fixed-point are both decimal-*inexact* (`0.10` is unrepresentable), which is a
//! correctness-and-audit defect for regulated values, not a rounding quirk.
//!
//! The scale is **type-level** (`Decimal<2>` and `Decimal<4>` are different
//! types), so a scale mismatch on add/sub/compare is a compile error and those
//! operations are exact and lossless. Lossy operations ([`Decimal::mul_round`],
//! [`Decimal::div_round`], [`Decimal::rescale`]) take an explicit output scale
//! and [`RoundingMode`] and return [`Result`] — the precision and rounding a
//! regulator asks about are forced to the surface, never defaulted silently.
//!
//! All arithmetic is safe-math: no bare `+ - * /`, no panic, no silent wrap.
//! Currency semantics (ISO 4217, per-currency scale) are a *profile* built on
//! this number, not part of it (ADR 0019).

use core::fmt;
use core::str::FromStr;

/// `10^n` as `i128`, or `None` if it exceeds `i128::MAX` (`n > 38`).
fn pow10(n: u32) -> Option<i128> {
    10i128.checked_pow(n)
}

/// How a lossy operation breaks a tie or drops precision. No mode is ever
/// applied implicitly — every lossy operation takes one explicitly.
///
/// `#[non_exhaustive]`: a regulator may demand a mode beyond these seven (e.g. a
/// half-toward-±∞ or a jurisdiction-specific tie rule); adding one must not be a
/// breaking change for spine consumers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RoundingMode {
    /// Round half to even ("banker's rounding") — ties go to the even digit.
    /// The recommended default for monetary/regulatory use (no cumulative bias).
    HalfEven,
    /// Round half away from zero (`2.5 → 3`, `-2.5 → -3`).
    HalfUp,
    /// Round half toward zero (`2.5 → 2`, `-2.5 → -2`).
    HalfDown,
    /// Truncate toward zero (drop the fraction).
    TowardZero,
    /// Round away from zero (any non-zero fraction increases magnitude).
    AwayFromZero,
    /// Round toward negative infinity.
    Floor,
    /// Round toward positive infinity.
    Ceil,
}

/// Why an arithmetic operation on [`Decimal`] failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ArithmeticError {
    /// The result (or an intermediate) exceeded the `i128` range.
    Overflow,
    /// Division by zero.
    DivideByZero,
}

impl fmt::Display for ArithmeticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArithmeticError::Overflow => f.write_str("decimal arithmetic overflow"),
            ArithmeticError::DivideByZero => f.write_str("decimal division by zero"),
        }
    }
}

impl core::error::Error for ArithmeticError {}

/// Why parsing a [`Decimal`] from text failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParseDecimalError {
    /// The input was empty (or only a sign).
    Empty,
    /// The input contained a character that is not a digit, sign, or point.
    InvalidDigit,
    /// More fractional digits than the type's `SCALE`.
    TooManyFractionalDigits,
    /// The value did not fit the `i128` mantissa at this scale.
    Overflow,
}

impl fmt::Display for ParseDecimalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseDecimalError::Empty => f.write_str("empty decimal"),
            ParseDecimalError::InvalidDigit => f.write_str("invalid character in decimal"),
            ParseDecimalError::TooManyFractionalDigits => {
                f.write_str("more fractional digits than the scale allows")
            }
            ParseDecimalError::Overflow => f.write_str("decimal out of range"),
        }
    }
}

impl core::error::Error for ParseDecimalError {}

/// A bounded, fixed-scale, base-ten-exact decimal: a signed `i128` mantissa
/// interpreted as `mantissa × 10^(-SCALE)`. See the module docs and ADR 0019.
///
/// ```
/// use themelio_foundation::primitives::{Decimal, RoundingMode};
///
/// let price = Decimal::<2>::from_str_exact("19.99").unwrap();
/// let qty = Decimal::<2>::from_str_exact("3.00").unwrap();
/// // Same-scale add is exact and lossless; cross-scale add does not compile.
/// let total = price.checked_add(price).unwrap();
/// assert_eq!(total.to_string(), "39.98");
/// // Lossy ops force the output scale + rounding to the surface.
/// let line: Decimal<2> = price.mul_round(qty, RoundingMode::HalfEven).unwrap();
/// assert_eq!(line.to_string(), "59.97");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Decimal<const SCALE: u32>(i128);

impl<const SCALE: u32> Decimal<SCALE> {
    /// Zero at this scale.
    pub const ZERO: Self = Self(0);

    /// Wrap a raw mantissa: the value is `mantissa × 10^(-SCALE)`.
    #[must_use]
    pub const fn from_mantissa(mantissa: i128) -> Self {
        Self(mantissa)
    }

    /// The raw mantissa (`value × 10^SCALE`).
    #[must_use]
    pub const fn mantissa(self) -> i128 {
        self.0
    }

    /// This type's scale (the number of fractional decimal digits).
    #[must_use]
    pub const fn scale(self) -> u32 {
        SCALE
    }

    /// Add another value of the **same scale** — exact and lossless; `None` on
    /// `i128` overflow. (A different-scale operand is a compile error.)
    #[must_use]
    pub const fn checked_add(self, rhs: Self) -> Option<Self> {
        match self.0.checked_add(rhs.0) {
            Some(sum) => Some(Self(sum)),
            None => None,
        }
    }

    /// Subtract another value of the **same scale** — exact; `None` on overflow.
    #[must_use]
    pub const fn checked_sub(self, rhs: Self) -> Option<Self> {
        match self.0.checked_sub(rhs.0) {
            Some(diff) => Some(Self(diff)),
            None => None,
        }
    }

    /// Add, saturating at the `i128` bounds instead of overflowing.
    #[must_use]
    pub const fn saturating_add(self, rhs: Self) -> Self {
        Self(self.0.saturating_add(rhs.0))
    }

    /// Subtract, saturating at the `i128` bounds.
    #[must_use]
    pub const fn saturating_sub(self, rhs: Self) -> Self {
        Self(self.0.saturating_sub(rhs.0))
    }

    /// Convert to a different scale: widening (`OUT > SCALE`) is exact; narrowing
    /// rounds the dropped digits per `mode`.
    ///
    /// # Errors
    /// [`ArithmeticError::Overflow`] if the rescaled mantissa exceeds `i128`.
    pub fn rescale<const OUT: u32>(
        self,
        mode: RoundingMode,
    ) -> Result<Decimal<OUT>, ArithmeticError> {
        rescale_mantissa(self.0, SCALE, OUT, mode)
            .map(Decimal::<OUT>)
            .ok_or(ArithmeticError::Overflow)
    }

    /// Round the value to `target_scale` fractional digits per `mode`, keeping
    /// the **same** `SCALE` type — the result is snapped to a `10^(SCALE −
    /// target_scale)` grid. A `target_scale ≥ SCALE` is a no-op. Useful when the
    /// rounding granularity is a runtime value (e.g. a currency's minor units),
    /// where the const-generic [`rescale`](Self::rescale) cannot apply.
    ///
    /// # Errors
    /// [`ArithmeticError::Overflow`] if snapping back to `SCALE` exceeds `i128`.
    pub fn round_to_scale(
        self,
        target_scale: u32,
        mode: RoundingMode,
    ) -> Result<Self, ArithmeticError> {
        let Some(drop) = SCALE.checked_sub(target_scale).filter(|drop| *drop > 0) else {
            return Ok(self); // target_scale >= SCALE: nothing to drop
        };
        let divisor = pow10(drop).ok_or(ArithmeticError::Overflow)?;
        let rounded = round_div(self.0, divisor, mode).ok_or(ArithmeticError::Overflow)?;
        rounded
            .checked_mul(divisor)
            .map(Self)
            .ok_or(ArithmeticError::Overflow)
    }

    /// Multiply by a value of any scale `R`, producing an explicit output scale
    /// `OUT` with explicit rounding.
    ///
    /// # Errors
    /// [`ArithmeticError::Overflow`] if the product or its rescaling exceeds `i128`.
    pub fn mul_round<const R: u32, const OUT: u32>(
        self,
        rhs: Decimal<R>,
        mode: RoundingMode,
    ) -> Result<Decimal<OUT>, ArithmeticError> {
        let product = self.0.checked_mul(rhs.0).ok_or(ArithmeticError::Overflow)?;
        let product_scale = SCALE.checked_add(R).ok_or(ArithmeticError::Overflow)?;
        rescale_mantissa(product, product_scale, OUT, mode)
            .map(Decimal::<OUT>)
            .ok_or(ArithmeticError::Overflow)
    }

    /// Divide by a value of any scale `R`, producing an explicit output scale
    /// `OUT` with explicit rounding.
    ///
    /// # Errors
    /// [`ArithmeticError::DivideByZero`] if `rhs` is zero;
    /// [`ArithmeticError::Overflow`] if an intermediate exceeds `i128`.
    pub fn div_round<const R: u32, const OUT: u32>(
        self,
        rhs: Decimal<R>,
        mode: RoundingMode,
    ) -> Result<Decimal<OUT>, ArithmeticError> {
        if rhs.0 == 0 {
            return Err(ArithmeticError::DivideByZero);
        }
        // value = (self.0·10^-S)/(rhs.0·10^-R); the OUT-scale mantissa is
        // round(self.0/rhs.0 · 10^(R − S + OUT)). Scale numerator or denominator
        // by the (signed) exponent, then round-divide.
        let exponent = i64::from(R)
            .checked_sub(i64::from(SCALE))
            .and_then(|partial| partial.checked_add(i64::from(OUT)))
            .ok_or(ArithmeticError::Overflow)?;
        let (numerator, denominator) = if exponent >= 0 {
            let factor = exponent_pow10(exponent)?;
            (
                self.0
                    .checked_mul(factor)
                    .ok_or(ArithmeticError::Overflow)?,
                rhs.0,
            )
        } else {
            let magnitude = exponent.checked_neg().ok_or(ArithmeticError::Overflow)?;
            let factor = exponent_pow10(magnitude)?;
            (
                self.0,
                rhs.0.checked_mul(factor).ok_or(ArithmeticError::Overflow)?,
            )
        };
        round_div(numerator, denominator, mode)
            .map(Decimal::<OUT>)
            .ok_or(ArithmeticError::Overflow)
    }

    /// Parse an exact decimal string (strict). See the [`FromStr`] impl.
    ///
    /// `Display` and `FromStr` round-trip exactly for every value **except**
    /// `from_mantissa(i128::MIN)`: its decimal string has magnitude `2^127`,
    /// which exceeds the parseable positive `i128` range, so re-parsing it yields
    /// [`ParseDecimalError::Overflow`] (the inherent two's-complement asymmetry).
    ///
    /// # Errors
    /// [`ParseDecimalError`] for empty, non-numeric, over-scale, or out-of-range input.
    pub fn from_str_exact(s: &str) -> Result<Self, ParseDecimalError> {
        s.parse()
    }
}

/// `10^n` as `i128` for a non-negative exponent given as `i64`, mapping an
/// out-of-range exponent to [`ArithmeticError::Overflow`].
fn exponent_pow10(exponent: i64) -> Result<i128, ArithmeticError> {
    let n = u32::try_from(exponent).map_err(|_| ArithmeticError::Overflow)?;
    pow10(n).ok_or(ArithmeticError::Overflow)
}

/// Rescale a mantissa from `from` to `to` decimal places: widen exactly,
/// narrow with rounding. `None` on `i128` overflow.
fn rescale_mantissa(mantissa: i128, from: u32, to: u32, mode: RoundingMode) -> Option<i128> {
    if from == to {
        return Some(mantissa);
    }
    let diff = from.abs_diff(to);
    let factor = pow10(diff)?;
    if to > from {
        mantissa.checked_mul(factor)
    } else {
        round_div(mantissa, factor, mode)
    }
}

/// Divide `numerator` by `divisor`, rounding the remainder per `mode`. Returns
/// `None` only on the (pathological) `i128` overflow of the rounding step.
/// Total: never panics, never divides by zero for the callers (which pass a
/// power of ten or a checked non-zero divisor).
fn round_div(numerator: i128, divisor: i128, mode: RoundingMode) -> Option<i128> {
    // Normalise to a positive divisor so the sign logic lives in the numerator.
    let (numerator, divisor) = if divisor < 0 {
        (numerator.checked_neg()?, divisor.checked_neg()?)
    } else {
        (numerator, divisor)
    };
    if divisor == 0 {
        return None;
    }
    let quotient = numerator.checked_div(divisor)?;
    let remainder = numerator.checked_rem(divisor)?;
    if remainder == 0 {
        return Some(quotient);
    }
    let sign: i128 = if numerator < 0 { -1 } else { 1 };
    let remainder_abs = remainder.unsigned_abs();
    let divisor_abs = divisor.unsigned_abs();
    // `2·remainder` vs `divisor`: Less / Equal (exact half) / Greater. Safe to
    // double — `remainder_abs < divisor_abs ≤ i128::MAX`, so `2·remainder_abs <
    // u128::MAX` and cannot overflow.
    let twice = remainder_abs.saturating_mul(2);
    let round_away = match mode {
        RoundingMode::TowardZero => false,
        RoundingMode::AwayFromZero => true,
        RoundingMode::Floor => sign < 0,
        RoundingMode::Ceil => sign > 0,
        RoundingMode::HalfUp => twice >= divisor_abs,
        RoundingMode::HalfDown => twice > divisor_abs,
        RoundingMode::HalfEven => {
            twice > divisor_abs || (twice == divisor_abs && quotient & 1 != 0)
        }
    };
    if round_away {
        quotient.checked_add(sign)
    } else {
        Some(quotient)
    }
}

impl<const SCALE: u32> fmt::Display for Decimal<SCALE> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mantissa = self.0;
        if SCALE == 0 {
            return write!(f, "{mantissa}");
        }
        let Some(divisor) = pow10(SCALE) else {
            // SCALE > 38 is degenerate (no power of ten fits i128); never panic.
            return write!(f, "{mantissa}e-{SCALE}");
        };
        let divisor = divisor.unsigned_abs();
        let abs = mantissa.unsigned_abs();
        let integer = abs.checked_div(divisor).unwrap_or(0);
        let fraction = abs.checked_rem(divisor).unwrap_or(0);
        if mantissa < 0 {
            f.write_str("-")?;
        }
        let width = SCALE as usize;
        write!(f, "{integer}.{fraction:0width$}")
    }
}

impl<const SCALE: u32> FromStr for Decimal<SCALE> {
    type Err = ParseDecimalError;

    fn from_str(s: &str) -> Result<Self, ParseDecimalError> {
        if s.is_empty() {
            return Err(ParseDecimalError::Empty);
        }
        let (negative, body) = match s.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, s),
        };
        if body.is_empty() {
            return Err(ParseDecimalError::Empty);
        }
        let (integer_part, fraction_part) = match body.split_once('.') {
            Some((integer, fraction)) => (integer, fraction),
            None => (body, ""),
        };
        // A point with no fractional digit ("12.") is malformed; a leading point
        // ("'.5") has no integer digit. Both are rejected.
        if integer_part.is_empty() || (body.contains('.') && fraction_part.is_empty()) {
            return Err(ParseDecimalError::InvalidDigit);
        }
        if !integer_part.bytes().all(|b| b.is_ascii_digit())
            || !fraction_part.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(ParseDecimalError::InvalidDigit);
        }
        if fraction_part.len() > SCALE as usize {
            return Err(ParseDecimalError::TooManyFractionalDigits);
        }
        let integer_value: i128 = integer_part
            .parse()
            .map_err(|_| ParseDecimalError::Overflow)?;
        let fraction_value: i128 = if fraction_part.is_empty() {
            0
        } else {
            fraction_part
                .parse()
                .map_err(|_| ParseDecimalError::Overflow)?
        };
        // Pad the fraction up to SCALE digits, then assemble `int·10^SCALE + frac`.
        let fraction_len =
            u32::try_from(fraction_part.len()).map_err(|_| ParseDecimalError::Overflow)?;
        let pad = SCALE
            .checked_sub(fraction_len)
            .ok_or(ParseDecimalError::Overflow)?;
        let scale_factor = pow10(SCALE).ok_or(ParseDecimalError::Overflow)?;
        let pad_factor = pow10(pad).ok_or(ParseDecimalError::Overflow)?;
        let fraction_scaled = fraction_value
            .checked_mul(pad_factor)
            .ok_or(ParseDecimalError::Overflow)?;
        let magnitude = integer_value
            .checked_mul(scale_factor)
            .and_then(|shifted| shifted.checked_add(fraction_scaled))
            .ok_or(ParseDecimalError::Overflow)?;
        let mantissa = if negative {
            magnitude.checked_neg().ok_or(ParseDecimalError::Overflow)?
        } else {
            magnitude
        };
        Ok(Self(mantissa))
    }
}

#[cfg(feature = "serde")]
impl<const SCALE: u32> serde::Serialize for Decimal<SCALE> {
    /// Serialise as an exact decimal **string**, never a JSON number, so
    /// exactness survives a round-trip through float-y formats.
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(feature = "serde")]
impl<'de, const SCALE: u32> serde::Deserialize<'de> for Decimal<SCALE> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // `Cow<str>`, not `&str`: borrow zero-copy when the format allows it, fall
        // back to owned for non-borrowing deserializers (`from_reader`, binary
        // formats) — otherwise the string contract would silently break there.
        let text = alloc::borrow::Cow::<str>::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}
