//! The `Config` seam — per-module dependency injection.
//!
//! `Config` is how an RTM stays environment-agnostic: it names the *types* a
//! module needs (its events, error, caller identity, clock, audit sink) without
//! committing to concrete implementations. A runtime composer supplies those
//! implementations; a kernel supplies its own. The trait *definition* is here
//! in the spine and is `no_std`; every implementation lives with its consumer
//! (the runtime tier wires `SystemClock`/`FileAuditLogger`; a test wires
//! `MockClock`/an in-memory sink). That symmetry is the whole point of the seam
//! (ADR 0001).

use crate::audit::AuditLogger;
use crate::error::DispatchError;
use crate::event::Event;
use crate::origin::OriginTrait;
use crate::time::Clock;

/// The per-module contract a runtime composes against.
///
/// Each associated type is supplied by the composer (hand-written today). The
/// bounds are the seam's invariants: events fold into a runtime-wide aggregate,
/// the module error composes into [`DispatchError`], and time and audit flow
/// through the spine ports rather than globals.
pub trait Config: 'static {
    /// The module's stable name — tags its audit entries and errors.
    const MODULE: &'static str;

    /// The runtime-wide event aggregate this module's events fold into.
    type RuntimeEvent: From<Self::Event>;

    /// The events this module emits.
    type Event: Event;

    /// The module's own error, composable into [`DispatchError`]. It is
    /// `Send + Sync + 'static` so it crosses the async/thread boundaries of a
    /// hosted dispatch.
    type Error: core::error::Error + Send + Sync + 'static + Into<DispatchError>;

    /// The caller-identity type each dispatch carries.
    type Origin: OriginTrait;

    /// The trusted clock this module reads time through (ADR 0002).
    type Clock: Clock;

    /// The audit sink this module records evidence to (ADR 0003).
    type Audit: AuditLogger;
}
