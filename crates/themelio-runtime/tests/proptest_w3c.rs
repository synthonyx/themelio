#![cfg(feature = "tracing")]

//! Compliance proof: W3C `traceparent` parser robustness (ADR 0014).
//!
//! Referenced by `docs/compliance.md` DORA Art. 17 — incident attribution must
//! be robust to malicious input: the parser never panics on arbitrary input,
//! and any value it accepts round-trips back to the same header.

use std::str::FromStr;

use proptest::prelude::*;
use themelio_runtime::tracing::TraceContext;

proptest! {
    // Arbitrary input never panics the parser (it returns a typed error).
    #[test]
    fn parser_never_panics(s in ".*") {
        let _ = TraceContext::from_str(&s);
    }

    // Arbitrary `-`-shaped input (the interesting near-miss space) never panics.
    #[test]
    fn dash_shaped_input_never_panics(
        a in "[0-9a-fA-F]{0,40}",
        b in "[0-9a-fA-F]{0,20}",
        c in "[0-9a-zA-Z]{0,4}",
    ) {
        let candidate = format!("00-{a}-{b}-{c}");
        let _ = TraceContext::from_str(&candidate);
    }

    // Anything the parser accepts re-formats to canonical output that parses
    // back to the same context (the formatter is canonical; input may be
    // lenient on hex case).
    #[test]
    fn accepted_input_reparses_stably(s in ".*") {
        if let Ok(ctx) = TraceContext::from_str(&s) {
            prop_assert_eq!(TraceContext::from_str(&ctx.to_string()), Ok(ctx));
        }
    }
}
