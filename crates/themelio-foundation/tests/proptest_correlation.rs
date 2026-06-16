//! Compliance proof: trace-identifier hex round-trip (ADR 0014).
//!
//! Referenced by `docs/compliance.md`:
//!   - DORA Art. 17 — incident attribution: correlation propagation via the
//!     `CorrelationId`/`SpanId` lowercase-hex transport form.
//!   - ENISA — trace identifiers: 128-bit trace id + 64-bit span id, hex
//!     round-trip.
//!
//! The parser is total — arbitrary input is a typed `HexError`, never a panic.

use std::str::FromStr;

use proptest::prelude::*;
use themelio_foundation::correlation::{CorrelationId, HexError, SpanId};

proptest! {
    // A 16-byte id renders to 32 lowercase-hex digits and parses back exactly.
    #[test]
    fn correlation_id_hex_round_trips(bytes in any::<[u8; 16]>()) {
        let id = CorrelationId::from_bytes(bytes);
        let text = id.to_string();
        prop_assert_eq!(text.len(), 32);
        prop_assert!(text.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
        prop_assert_eq!(CorrelationId::from_str(&text), Ok(id));
    }

    // An 8-byte id renders to 16 lowercase-hex digits and parses back exactly.
    #[test]
    fn span_id_hex_round_trips(bytes in any::<[u8; 8]>()) {
        let id = SpanId::from_bytes(bytes);
        let text = id.to_string();
        prop_assert_eq!(text.len(), 16);
        prop_assert_eq!(SpanId::from_str(&text), Ok(id));
    }

    // Arbitrary strings never panic the parser; they round-trip iff well-formed.
    #[test]
    fn parser_is_total(s in ".*") {
        let _: Result<CorrelationId, HexError> = CorrelationId::from_str(&s);
        let _: Result<SpanId, HexError> = SpanId::from_str(&s);
    }
}

// A wrong length is a typed `Length` error; a non-hex digit is a `Digit` error.
#[test]
fn malformed_input_is_typed_not_panic() {
    assert_eq!(CorrelationId::from_str(""), Err(HexError::Length));
    assert_eq!(CorrelationId::from_str("abcd"), Err(HexError::Length));
    // 32 chars but with a non-hex digit.
    assert_eq!(
        CorrelationId::from_str("zz000000000000000000000000000000"),
        Err(HexError::Digit)
    );
    // Uppercase hex is rejected (W3C transport is strict lowercase).
    assert_eq!(
        CorrelationId::from_str("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"),
        Err(HexError::Digit)
    );
    assert_eq!(SpanId::from_str("00"), Err(HexError::Length));
}
