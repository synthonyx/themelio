//! Compass's control catalogue — **product policy, deliberately not a spine type**.
//!
//! This module is the heart of the M2 falsification test. A [`Control`] maps a
//! regulation to a chosen bound and turns audit evidence into a customer-facing
//! verdict. That is policy, and it lives *here*, in the consumer. The spine
//! supplies only the mechanism-neutral pieces — the `Traceability` bound and the
//! `traceable_within` predicate. If a `Control`-shaped type ever appeared in
//! `themelio-foundation`, M2 would have failed.

use std::time::Duration;

use themelio::foundation::audit::{AuditEntry, Hasher};

/// A regulatory control in Compass's catalogue.
///
/// Product policy: the *choice* of which divergence bound discharges which
/// regulation for which workload is Compass's (RR-1 — the RTS 25 tier is the
/// product's call), expressed over the spine's trusted-time primitive.
#[derive(Debug, Clone)]
pub struct Control {
    /// Stable identifier in Compass's control catalogue.
    pub id: &'static str,
    /// The obligation this control discharges, in plain language.
    pub description: &'static str,
    /// The maximum clock divergence from UTC this control asserts.
    pub max_divergence: Duration,
}

/// The outcome of evaluating a [`Control`] over a chain of audit evidence — a
/// customer-facing compliance verdict, again product-side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComplianceReport {
    /// The control that was evaluated.
    pub control_id: &'static str,
    /// Whether every evaluated entry satisfied the control's bound.
    pub satisfied: bool,
    /// How many entries were evaluated.
    pub entries_evaluated: usize,
    /// Sequence numbers of the entries that violated the bound.
    pub violations: Vec<u64>,
}

impl Control {
    /// Evaluate this control over a chain of audit evidence: satisfied iff every
    /// entry's reading is traceable within the control's bound.
    ///
    /// The predicate (`traceable_within`) and the bound (`Traceability`) are
    /// spine primitives; assembling them into a control verdict is product
    /// policy. Note this reads only the evidence — it does **not** re-verify the
    /// chain's integrity, which is `verify_chain`'s separate concern.
    #[must_use]
    pub fn evaluate<H: Hasher>(&self, chain: &[AuditEntry<H>]) -> ComplianceReport {
        let violations: Vec<u64> = chain
            .iter()
            .filter(|entry| !entry.record.time.traceable_within(self.max_divergence))
            .map(|entry| entry.sequence)
            .collect();
        ComplianceReport {
            control_id: self.id,
            satisfied: violations.is_empty(),
            entries_evaluated: chain.len(),
            violations,
        }
    }
}
