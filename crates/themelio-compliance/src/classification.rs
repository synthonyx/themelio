//! Severity and incident/entity classification.

/// How serious an event or incident is. Ordered `Info < Low < Medium < High <
/// Critical` so a consumer can threshold (e.g. DORA Art. 19 fires on
/// `>= Critical`). The *thresholds* a framework attaches are product policy;
/// the spine carries only the ordered taxonomy.
///
/// The order is a committed contract: variants are **append-only** at the high
/// end. Inserting an intermediate tier would silently shift every consumer's
/// threshold and is a breaking semantic change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Severity {
    /// Informational; no action implied.
    Info,
    /// Low impact.
    Low,
    /// Moderate impact.
    Medium,
    /// High impact.
    High,
    /// Critical impact.
    Critical,
}

/// The classification tier of an ICT/security incident, ordered by escalation
/// (`Minor < Significant < Major`). Frameworks (DORA, NIS2) profile their
/// reporting thresholds over this; the determination logic is product policy.
/// Append-only at the high end, like [`Severity`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum IncidentClass {
    /// A minor incident.
    Minor,
    /// A significant incident.
    Significant,
    /// A major incident (the highest reporting tier).
    Major,
}

/// NIS2 entity classification (Art. 3): the two tiers of in-scope entity. The
/// spine carries the marker; which tier an operator is, and the heightened
/// duties it implies, are the consuming product's policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Nis2Class {
    /// An "important" entity.
    Important,
    /// An "essential" entity (the heightened tier).
    Essential,
}
