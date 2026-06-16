//! Themelio numeric primitives (spine tier; the `primitives` feature).
//!
//! Safe-math numeric building blocks: [`Decimal`](crate::primitives::decimal::Decimal) — an exact decimal
//! fixed-point number (ADR 0019) for monetary amounts, thresholds, rates, and
//! ratios — and [`Money`](crate::primitives::money::Money) over an ISO-4217 [`Currency`](crate::primitives::currency::Currency) (ADR 0020). `no_std`,
//! synchronous, no `unsafe`. Formerly the `themelio-primitives` crate (merged
//! into the foundation spine; ADR 0025).

pub mod currency;
pub mod decimal;
pub mod money;

pub use currency::{Currency, CurrencyError};
pub use decimal::{ArithmeticError, Decimal, ParseDecimalError, RoundingMode};
pub use money::{Money, MoneyError};
