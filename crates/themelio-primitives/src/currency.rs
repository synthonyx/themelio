//! ISO 4217 currency (ADR 0020).
//!
//! A curated set of currencies with their minor-unit scale, backed by a `const`
//! table (`no_std`, no I/O). The set + minor-unit digits are sourced from the
//! ISO 4217 register; it is a starter set (predominantly EU + majors, plus the
//! scale-0 and scale-3 cases) and grows as consumers need — hence
//! `#[non_exhaustive]`. Minor units change rarely but do (redenominations); the
//! table is data on a review cadence (ADR 0020).

use core::fmt;
use core::str::FromStr;

/// An ISO 4217 currency. `#[non_exhaustive]`: the supported set grows without a
/// breaking change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Currency {
    /// Euro.
    Eur,
    /// US dollar.
    Usd,
    /// Pound sterling.
    Gbp,
    /// Swiss franc.
    Chf,
    /// Swedish krona.
    Sek,
    /// Norwegian krone.
    Nok,
    /// Danish krone.
    Dkk,
    /// Polish złoty.
    Pln,
    /// Czech koruna.
    Czk,
    /// Hungarian forint.
    Huf,
    /// Romanian leu.
    Ron,
    /// Bulgarian lev.
    Bgn,
    /// Canadian dollar.
    Cad,
    /// Australian dollar.
    Aud,
    /// Japanese yen — zero minor units.
    Jpy,
    /// Bahraini dinar — three minor units.
    Bhd,
    /// Kuwaiti dinar — three minor units.
    Kwd,
    /// Omani rial — three minor units.
    Omr,
}

impl Currency {
    /// The ISO 4217 three-letter alphabetic code (e.g. `"EUR"`).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Currency::Eur => "EUR",
            Currency::Usd => "USD",
            Currency::Gbp => "GBP",
            Currency::Chf => "CHF",
            Currency::Sek => "SEK",
            Currency::Nok => "NOK",
            Currency::Dkk => "DKK",
            Currency::Pln => "PLN",
            Currency::Czk => "CZK",
            Currency::Huf => "HUF",
            Currency::Ron => "RON",
            Currency::Bgn => "BGN",
            Currency::Cad => "CAD",
            Currency::Aud => "AUD",
            Currency::Jpy => "JPY",
            Currency::Bhd => "BHD",
            Currency::Kwd => "KWD",
            Currency::Omr => "OMR",
        }
    }

    /// The number of minor-unit (fractional) decimal digits the currency settles
    /// at — JPY 0, most 2, the Gulf dinars 3.
    #[must_use]
    pub const fn minor_units(self) -> u32 {
        match self {
            Currency::Jpy => 0,
            Currency::Bhd | Currency::Kwd | Currency::Omr => 3,
            _ => 2,
        }
    }

    /// Look up a currency by its ISO 4217 alphabetic code, or `None` if it is not
    /// in the supported set.
    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        let currency = match code {
            "EUR" => Currency::Eur,
            "USD" => Currency::Usd,
            "GBP" => Currency::Gbp,
            "CHF" => Currency::Chf,
            "SEK" => Currency::Sek,
            "NOK" => Currency::Nok,
            "DKK" => Currency::Dkk,
            "PLN" => Currency::Pln,
            "CZK" => Currency::Czk,
            "HUF" => Currency::Huf,
            "RON" => Currency::Ron,
            "BGN" => Currency::Bgn,
            "CAD" => Currency::Cad,
            "AUD" => Currency::Aud,
            "JPY" => Currency::Jpy,
            "BHD" => Currency::Bhd,
            "KWD" => Currency::Kwd,
            "OMR" => Currency::Omr,
            _ => return None,
        };
        Some(currency)
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl FromStr for Currency {
    type Err = CurrencyError;

    fn from_str(s: &str) -> Result<Self, CurrencyError> {
        Currency::from_code(s).ok_or(CurrencyError::Unknown)
    }
}

/// Why a currency code could not be resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CurrencyError {
    /// The code is not in the supported set.
    Unknown,
}

impl fmt::Display for CurrencyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CurrencyError::Unknown => f.write_str("unknown or unsupported currency code"),
        }
    }
}

impl core::error::Error for CurrencyError {}

#[cfg(feature = "serde")]
impl serde::Serialize for Currency {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Currency {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let code = alloc::borrow::Cow::<str>::deserialize(deserializer)?;
        Currency::from_code(&code).ok_or_else(|| serde::de::Error::custom("unknown currency code"))
    }
}
