//! Evidence ingestion: turning business events into a verifiable audit chain.
//!
//! A GRC product ingests events from the systems it governs and records them as
//! attributable, tamper-evident audit evidence. Here that is the spine's
//! `Hasher`-parametric chain over BLAKE3 (the hosted default) — no product type
//! required.

use themelio::audit::Blake3;
use themelio::foundation::audit::{AuditEntry, AuditRecord, ChainError};
use themelio::foundation::correlation::CorrelationId;
use themelio::foundation::origin::{OriginSnapshot, PrincipalId};
use themelio::foundation::time::{Clock, TrustedInstant};

/// A business event Compass ingests as audit evidence (product-side).
#[derive(Debug, Clone)]
pub struct Event {
    /// Who performed the action.
    pub principal: String,
    /// What happened — an opaque, product-defined label.
    pub action: String,
}

impl Event {
    /// Build an event.
    #[must_use]
    pub fn new(principal: impl Into<String>, action: impl Into<String>) -> Self {
        Self {
            principal: principal.into(),
            action: action.into(),
        }
    }

    /// Turn this event into the spine's audit record, stamped with `instant`.
    fn into_record(self, instant: TrustedInstant) -> AuditRecord {
        AuditRecord::new(
            instant,
            OriginSnapshot::Principal(PrincipalId::new(self.principal)),
            CorrelationId::NIL,
            self.action,
        )
    }
}

/// Ingest `events` into a verifiable BLAKE3 audit chain, stamping each with the
/// supplied [`Clock`]. The chain it returns can be `verify_chain`'d and fed to a
/// `Control`.
///
/// # Errors
/// [`ChainError::SequenceOverflow`] if more than `u64::MAX` events are ingested.
pub fn ingest<C: Clock>(
    clock: &C,
    events: Vec<Event>,
) -> Result<Vec<AuditEntry<Blake3>>, ChainError> {
    let records = events
        .into_iter()
        .map(|event| event.into_record(clock.now()))
        .collect();
    chain_records(records)
}

/// Link a sequence of pre-built records into a verifiable BLAKE3 chain. Useful
/// when the caller controls each reading directly (e.g. tests).
///
/// # Errors
/// [`ChainError::SequenceOverflow`] if more than `u64::MAX` records are linked.
pub fn chain_records(records: Vec<AuditRecord>) -> Result<Vec<AuditEntry<Blake3>>, ChainError> {
    let mut chain: Vec<AuditEntry<Blake3>> = Vec::new();
    for record in records {
        let entry = match chain.last() {
            None => AuditEntry::genesis(record),
            Some(previous) => AuditEntry::link(previous, record)?,
        };
        chain.push(entry);
    }
    Ok(chain)
}
