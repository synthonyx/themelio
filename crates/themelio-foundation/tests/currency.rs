#![cfg(feature = "primitives")]
//! `Currency` (ISO 4217) behaviour (ADR 0020). Outside the matrix glob.

use std::str::FromStr;

use themelio_foundation::primitives::{Currency, CurrencyError};

#[test]
fn code_and_minor_units() {
    assert_eq!(Currency::Eur.code(), "EUR");
    assert_eq!(Currency::Eur.minor_units(), 2);
    assert_eq!(Currency::Jpy.minor_units(), 0); // no minor unit
    assert_eq!(Currency::Bhd.minor_units(), 3); // Gulf dinar
    assert_eq!(Currency::Usd.minor_units(), 2);
}

#[test]
fn code_round_trips() {
    for currency in [
        Currency::Eur,
        Currency::Jpy,
        Currency::Bhd,
        Currency::Gbp,
        Currency::Omr,
    ] {
        assert_eq!(Currency::from_code(currency.code()), Some(currency));
        assert_eq!(currency.to_string(), currency.code());
        assert_eq!(Currency::from_str(currency.code()), Ok(currency));
    }
}

#[test]
fn unknown_code_is_typed() {
    assert_eq!(Currency::from_code("XYZ"), None);
    assert_eq!(Currency::from_code("eur"), None); // case-sensitive
    assert_eq!(Currency::from_str("ZZZ"), Err(CurrencyError::Unknown));
}
