//! Correlation identifiers (spine tier).
//!
//! A [`CorrelationId`] ties together the events and audit entries produced
//! while handling one logical request, and a [`SpanId`] names one operation
//! within it. The spine defines the *values* and their lowercase-hex transport
//! form (the W3C Trace Context trace-id / parent-id encoding); how they are
//! generated (an RNG port) and propagated (the W3C `traceparent` header) is
//! runtime-tier. The 16- and 8-byte widths match the W3C trace-id and
//! parent-id, so a hosted adapter can map between the two without loss.

use core::fmt;
use core::str::FromStr;

/// A 128-bit correlation identifier (16 bytes), tying together the events and
/// audit entries of one logical request. Its `Display`/`FromStr` are its
/// lowercase-hex form (32 hex digits).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CorrelationId([u8; 16]);

impl CorrelationId {
    /// The nil id (all-zero) — "no correlation". Matches the W3C invalid
    /// trace-id; used for system-initiated actions that belong to no request.
    pub const NIL: Self = Self([0u8; 16]);

    /// Construct from the raw 16-byte value.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    /// The raw 16-byte value (the form used for canonical encoding).
    #[must_use]
    pub const fn to_bytes(self) -> [u8; 16] {
        self.0
    }

    /// Whether this is the nil id (no correlation).
    #[must_use]
    pub fn is_nil(self) -> bool {
        self == Self::NIL
    }
}

impl fmt::Display for CorrelationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_hex(&self.0, f)
    }
}

impl FromStr for CorrelationId {
    type Err = HexError;

    fn from_str(s: &str) -> Result<Self, HexError> {
        parse_hex(s).map(Self)
    }
}

/// A 64-bit span identifier (8 bytes), naming one operation within a
/// correlated request (the W3C Trace Context parent-id). Its `Display`/`FromStr`
/// are its lowercase-hex form (16 hex digits).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpanId([u8; 8]);

impl SpanId {
    /// The nil id (all-zero) — the W3C invalid parent-id.
    pub const NIL: Self = Self([0u8; 8]);

    /// Construct from the raw 8-byte value.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 8]) -> Self {
        Self(bytes)
    }

    /// The raw 8-byte value.
    #[must_use]
    pub const fn to_bytes(self) -> [u8; 8] {
        self.0
    }

    /// Whether this is the nil id.
    #[must_use]
    pub fn is_nil(self) -> bool {
        self == Self::NIL
    }
}

impl fmt::Display for SpanId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_hex(&self.0, f)
    }
}

impl FromStr for SpanId {
    type Err = HexError;

    fn from_str(s: &str) -> Result<Self, HexError> {
        parse_hex(s).map(Self)
    }
}

/// Why parsing a hex identifier ([`CorrelationId`] / [`SpanId`]) failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum HexError {
    /// The input was not the expected number of hex digits.
    Length,
    /// The input contained a non-hex-digit character.
    Digit,
}

impl fmt::Display for HexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HexError::Length => f.write_str("wrong number of hex digits"),
            HexError::Digit => f.write_str("invalid hex digit"),
        }
    }
}

impl core::error::Error for HexError {}

/// Write `bytes` as lowercase hex.
fn write_hex(bytes: &[u8], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    for byte in bytes {
        write!(f, "{byte:02x}")?;
    }
    Ok(())
}

/// Parse exactly `2·N` hex digits into an `N`-byte array. Safe-math throughout
/// (no bare arithmetic) and total — any malformed input is a [`HexError`].
fn parse_hex<const N: usize>(s: &str) -> Result<[u8; N], HexError> {
    let expected = N.checked_mul(2).ok_or(HexError::Length)?;
    let bytes = s.as_bytes();
    if bytes.len() != expected {
        return Err(HexError::Length);
    }
    // Strict lowercase hex — the W3C Trace Context transport form. A conformant
    // parser rejects uppercase, so the canonical (`Display`) form round-trips
    // exactly and the downstream W3C surface stays conformant.
    if !bytes
        .iter()
        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err(HexError::Digit);
    }
    let mut out = [0u8; N];
    for (slot, pair) in out.iter_mut().zip(bytes.chunks_exact(2)) {
        let text = core::str::from_utf8(pair).map_err(|_| HexError::Digit)?;
        *slot = u8::from_str_radix(text, 16).map_err(|_| HexError::Digit)?;
    }
    Ok(out)
}
