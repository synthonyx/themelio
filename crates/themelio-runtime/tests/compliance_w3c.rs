#![cfg(feature = "tracing")]

//! Compliance proof: W3C `traceparent` parse/format (ADR 0014).
//!
//! Referenced by `docs/compliance.md`:
//!   - DORA Art. 17 — incident attribution across services: the W3C
//!     `traceparent` parser/formatter.
//!   - ISO 27001 A.8.16 — monitoring: propagating correlation via `TraceContext`.

use std::str::FromStr;

use themelio_foundation::correlation::{CorrelationId, SpanId};
use themelio_runtime::tracing::{TraceContext, TraceParentError};

fn context(sampled: bool) -> TraceContext {
    TraceContext::new(
        CorrelationId::from_bytes([0x4b; 16]),
        SpanId::from_bytes([0x2a; 8]),
        sampled,
    )
}

// DORA Art. 17 / ISO A.8.16: a context round-trips through the traceparent form.
#[test]
fn trace_context_round_trips() {
    for sampled in [false, true] {
        let ctx = context(sampled);
        let header = ctx.to_string();
        assert_eq!(TraceContext::from_str(&header), Ok(ctx));
    }
}

// The formatted header matches the W3C `00-<32hex>-<16hex>-<2hex>` shape exactly.
#[test]
fn formats_to_exact_w3c_header() {
    assert_eq!(
        context(true).to_string(),
        "00-4b4b4b4b4b4b4b4b4b4b4b4b4b4b4b4b-2a2a2a2a2a2a2a2a-01"
    );
    assert_eq!(
        context(false).to_string(),
        "00-4b4b4b4b4b4b4b4b4b4b4b4b4b4b4b4b-2a2a2a2a2a2a2a2a-00"
    );
}

// A real-world W3C example vector parses, with the sampled bit read from flags.
#[test]
fn parses_w3c_example_vector() {
    let header = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    let ctx = TraceContext::from_str(header).unwrap();
    assert!(ctx.sampled());
    assert_eq!(ctx.to_string(), header);
}

// Malformed inputs are typed errors, never panics.
#[test]
fn rejects_malformed_headers() {
    // Wrong shape (too few fields).
    assert_eq!(
        TraceContext::from_str("00-abc"),
        Err(TraceParentError::Format)
    );
    // Unsupported version.
    assert_eq!(
        TraceContext::from_str("01-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"),
        Err(TraceParentError::Version)
    );
    // All-zero trace id (W3C-invalid).
    assert_eq!(
        TraceContext::from_str("00-00000000000000000000000000000000-00f067aa0ba902b7-01"),
        Err(TraceParentError::TraceId)
    );
    // All-zero span id (W3C-invalid).
    assert_eq!(
        TraceContext::from_str("00-4bf92f3577b34da6a3ce929d0e0e4736-0000000000000000-01"),
        Err(TraceParentError::SpanId)
    );
    // Bad flags.
    assert_eq!(
        TraceContext::from_str("00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-zz"),
        Err(TraceParentError::Flags)
    );
}
