//! The dispatch context — the wired ports a module reads through.

use std::fmt;
use std::sync::Mutex;

use themelio_foundation::audit::{AuditEntry, AuditLogger, AuditRecord};
use themelio_foundation::config::Config;
use themelio_foundation::error::DispatchError;
use themelio_foundation::time::{Clock, TrustedInstant};

/// The ports a dispatch reads through, for a module [`Config`].
///
/// The runtime owns the port instances; a dispatch borrows them via the
/// context. Time is read through [`Config::Clock`]; records append to
/// [`Config::Audit`] behind a `std::sync::Mutex` — the append is synchronous,
/// so no guard is ever held across an `.await` (and the `+ Send` bound on a
/// dispatch future makes the compiler enforce that). See ADR 0005.
pub struct Context<C: Config> {
    clock: C::Clock,
    audit: Mutex<C::Audit>,
}

impl<C: Config> Context<C> {
    /// Wire a context from a clock and an audit sink.
    pub fn new(clock: C::Clock, audit: C::Audit) -> Self {
        Self {
            clock,
            audit: Mutex::new(audit),
        }
    }

    /// The current trusted instant (ADR 0002).
    #[must_use]
    pub fn now(&self) -> TrustedInstant {
        self.clock.now()
    }

    /// Append a record to the audit chain, returning the linked entry. The
    /// sink's error composes into [`DispatchError`], tagged with the module.
    ///
    /// # Errors
    /// [`DispatchError::Module`] if the audit sink fails or its lock is poisoned.
    pub fn record(
        &self,
        record: AuditRecord,
    ) -> Result<AuditEntry<<C::Audit as AuditLogger>::Hasher>, DispatchError> {
        let mut audit = self
            .audit
            .lock()
            .map_err(|_| DispatchError::module(C::MODULE, AuditSinkPoisoned))?;
        audit
            .append(record)
            .map_err(|error| DispatchError::module(C::MODULE, error))
    }
}

/// The audit sink's lock was poisoned by a panic in another holder.
#[derive(Debug)]
struct AuditSinkPoisoned;

impl fmt::Display for AuditSinkPoisoned {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("audit sink lock poisoned")
    }
}

impl std::error::Error for AuditSinkPoisoned {}
