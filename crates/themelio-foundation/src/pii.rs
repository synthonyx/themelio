//! Personal-data tagging (ADR 0008).
//!
//! [`Pii<T, C>`] tags a value with its regulatory *category* in the type
//! system, so personal data redacts in logs, routes for erasure, and is handled
//! per its sensitivity. The [`PiiCategory`] trait is mechanism-neutral and lives
//! here; the concrete GDPR categories (`Personal`/`Pseudonymous`/`Sensitive`)
//! live in `themelio-compliance` — keeping this spine crate free of
//! framework-named types.
//!
//! Serde is behind the optional, default-off `serde` feature: with it on,
//! `Pii<T, C>` round-trips *transparently* (the category rides in the type, not
//! the bytes); with it off, the spine pulls nothing.

use core::fmt;
use core::marker::PhantomData;

/// The regulatory category a piece of personal data belongs to.
///
/// Implemented by zero-sized marker types (e.g. `themelio_foundation::compliance::Sensitive`).
/// `CATEGORY` is the label that drives redaction display and erasure routing.
pub trait PiiCategory {
    /// The category label (e.g. `"personal"`, `"sensitive"`).
    const CATEGORY: &'static str;
}

/// Personal data tagged with its [`PiiCategory`].
///
/// [`Debug`] prints `Pii<CATEGORY>(<redacted>)` — the category, never the value.
/// The value is reachable only through [`get`](Pii::get) / [`into_inner`](Pii::into_inner).
pub struct Pii<T, C: PiiCategory> {
    value: T,
    _category: PhantomData<C>,
}

impl<T, C: PiiCategory> Pii<T, C> {
    /// Tag `value` with category `C`.
    #[must_use]
    pub fn new(value: T) -> Self {
        Self {
            value,
            _category: PhantomData,
        }
    }

    /// Borrow the tagged value.
    #[must_use]
    pub fn get(&self) -> &T {
        &self.value
    }

    /// Unwrap the tagged value.
    #[must_use]
    pub fn into_inner(self) -> T {
        self.value
    }

    /// This data's category label (`C::CATEGORY`).
    #[must_use]
    pub fn category(&self) -> &'static str {
        C::CATEGORY
    }
}

impl<T, C: PiiCategory> fmt::Debug for Pii<T, C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Pii<{}>(<redacted>)", C::CATEGORY)
    }
}

#[cfg(feature = "serde")]
impl<T, C> serde::Serialize for Pii<T, C>
where
    T: serde::Serialize,
    C: PiiCategory,
{
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Transparent: the category lives in the type, not the wire bytes.
        self.value.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de, T, C> serde::Deserialize<'de> for Pii<T, C>
where
    T: serde::Deserialize<'de>,
    C: PiiCategory,
{
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self::new(T::deserialize(deserializer)?))
    }
}
