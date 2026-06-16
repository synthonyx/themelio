//! Themelio parameter primitives (spine tier).
//!
//! Safe-math numeric building blocks used by every RTM. `#![no_std]`,
//! synchronous, no `unsafe`. Today this is [`Decimal`] — an exact decimal
//! fixed-point number (ADR 0019) for monetary amounts, thresholds, rates, and
//! ratios; the `Get<T>` parameter-source pattern lands alongside it.

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs)]

extern crate alloc;

pub mod currency;
pub mod decimal;
pub mod money;

pub use currency::{Currency, CurrencyError};
pub use decimal::{ArithmeticError, Decimal, ParseDecimalError, RoundingMode};
pub use money::{Money, MoneyError};
