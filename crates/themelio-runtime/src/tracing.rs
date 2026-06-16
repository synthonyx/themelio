//! Themelio runtime-tier W3C Trace Context.
//!
//! [`TraceContext`](crate::tracing::TraceContext) pairs the spine trace identifiers ([`CorrelationId`](themelio_foundation::correlation::CorrelationId) as the
//! trace id, [`SpanId`](themelio_foundation::correlation::SpanId)) with the sampled flag, and renders/parses the W3C
//! `traceparent` header form `00-<32hex>-<16hex>-<2hex>` (ADR 0014). The parser
//! is **total** — any malformed input is a typed [`TraceParentError`](crate::tracing::TraceParentError), never a
//! panic.
//!
//! The parse/format core takes no async-runtime dependency. The optional
//! `tracing-tokio` feature adds a task-local current-context carrier for
//! in-process propagation.

use core::fmt;
use core::str::FromStr;

use themelio_foundation::correlation::{CorrelationId, SpanId};

/// A W3C trace context: which trace and span an operation belongs to, and
/// whether the trace is sampled.
///
/// `#[non_exhaustive]`: the W3C trace-flags has further bits and a companion
/// `tracestate` header, so future fields arrive via additional constructors,
/// not by widening [`new`](TraceContext::new).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TraceContext {
    trace_id: CorrelationId,
    span_id: SpanId,
    sampled: bool,
}

impl TraceContext {
    /// A context for `trace_id` / `span_id` with the given sampled flag.
    #[must_use]
    pub fn new(trace_id: CorrelationId, span_id: SpanId, sampled: bool) -> Self {
        Self {
            trace_id,
            span_id,
            sampled,
        }
    }

    /// The trace this operation belongs to.
    #[must_use]
    pub fn trace_id(&self) -> CorrelationId {
        self.trace_id
    }

    /// The span naming this operation.
    #[must_use]
    pub fn span_id(&self) -> SpanId {
        self.span_id
    }

    /// Whether the trace is sampled (the low bit of the W3C trace-flags).
    #[must_use]
    pub fn sampled(&self) -> bool {
        self.sampled
    }
}

impl fmt::Display for TraceContext {
    /// The W3C `traceparent` form `00-<trace-id>-<span-id>-<flags>`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let flags = u8::from(self.sampled);
        write!(f, "00-{}-{}-{flags:02x}", self.trace_id, self.span_id)
    }
}

impl FromStr for TraceContext {
    type Err = TraceParentError;

    /// Parse a W3C `traceparent`. Rejects the wrong shape, an unsupported
    /// version, bad hex, or the W3C-invalid all-zero trace/span ids.
    fn from_str(s: &str) -> Result<Self, TraceParentError> {
        let mut parts = s.split('-');
        let version = parts.next().ok_or(TraceParentError::Format)?;
        let trace = parts.next().ok_or(TraceParentError::Format)?;
        let span = parts.next().ok_or(TraceParentError::Format)?;
        let flags = parts.next().ok_or(TraceParentError::Format)?;
        if parts.next().is_some() {
            return Err(TraceParentError::Format);
        }

        if version != "00" {
            return Err(TraceParentError::Version);
        }

        let trace_id = CorrelationId::from_str(trace).map_err(|_| TraceParentError::TraceId)?;
        if trace_id.is_nil() {
            return Err(TraceParentError::TraceId);
        }
        let span_id = SpanId::from_str(span).map_err(|_| TraceParentError::SpanId)?;
        if span_id.is_nil() {
            return Err(TraceParentError::SpanId);
        }

        if flags.len() != 2 {
            return Err(TraceParentError::Flags);
        }
        let flag_byte = u8::from_str_radix(flags, 16).map_err(|_| TraceParentError::Flags)?;
        let sampled = flag_byte & 0x01 != 0;

        Ok(Self {
            trace_id,
            span_id,
            sampled,
        })
    }
}

/// Why parsing a W3C `traceparent` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TraceParentError {
    /// The header was not four `-`-separated fields.
    Format,
    /// The version field was not the supported `00`.
    Version,
    /// The trace-id field was not 32 hex digits, or was the all-zero invalid id.
    TraceId,
    /// The span-id field was not 16 hex digits, or was the all-zero invalid id.
    SpanId,
    /// The trace-flags field was not two hex digits.
    Flags,
}

impl fmt::Display for TraceParentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TraceParentError::Format => {
                f.write_str("traceparent must be four '-'-separated fields")
            }
            TraceParentError::Version => f.write_str("unsupported traceparent version"),
            TraceParentError::TraceId => f.write_str("invalid traceparent trace-id"),
            TraceParentError::SpanId => f.write_str("invalid traceparent span-id"),
            TraceParentError::Flags => f.write_str("invalid traceparent trace-flags"),
        }
    }
}

impl core::error::Error for TraceParentError {}

/// In-process propagation of the current [`TraceContext`] via a tokio
/// task-local (enable the `tracing-tokio` feature).
#[cfg(feature = "tracing-tokio")]
mod propagation {
    use super::TraceContext;

    tokio::task_local! {
        static CURRENT: TraceContext;
    }

    /// Run `future` with `context` as the current trace context.
    pub async fn scope<F>(context: TraceContext, future: F) -> F::Output
    where
        F: core::future::Future,
    {
        CURRENT.scope(context, future).await
    }

    /// The current [`TraceContext`], if one is set on this task.
    #[must_use]
    pub fn current() -> Option<TraceContext> {
        CURRENT.try_with(|context| *context).ok()
    }
}

#[cfg(feature = "tracing-tokio")]
pub use propagation::{current, scope};
