#![cfg(feature = "compliance")]
//! Compliance proof: the regulatory taxonomy (ADR 0008).
//!
//! Referenced by `docs/compliance.md`:
//!   - GDPR Art. 4(1)/4(5)/9 — the personal-data category markers.
//!   - GDPR Art. 17 — the `Erasable` trait surface (the backend fan-out is deferred).
//!   - GDPR Art. 5(1)(e) — the `RetentionPolicy` storage-limitation predicate.
//!   - DORA Art. 18 / NIS2 Art. 21 — the ordered severity taxonomy.
//!   - NIS2 Art. 3 — the essential/important entity classification.

use core::time::Duration;

use themelio_foundation::compliance::{
    DataSubjectId, Erasable, IncidentClass, Nis2Class, Personal, Pseudonymous, RetentionPolicy,
    Sensitive, Severity,
};
use themelio_foundation::pii::PiiCategory;
use themelio_foundation::time::{MonotonicNanos, Traceability, TrustedInstant, WallClock};

// DORA Art. 18 / NIS2 Art. 21: severity is an ordered taxonomy a product can
// threshold.
#[test]
fn severity_is_ordered() {
    assert!(Severity::Info < Severity::Low);
    assert!(Severity::Low < Severity::Medium);
    assert!(Severity::Medium < Severity::High);
    assert!(Severity::High < Severity::Critical);
}

// Incident classification escalates Minor < Significant < Major.
#[test]
fn incident_class_is_ordered() {
    assert!(IncidentClass::Minor < IncidentClass::Significant);
    assert!(IncidentClass::Significant < IncidentClass::Major);
}

// NIS2 Art. 3: "essential" is the heightened tier above "important".
#[test]
fn nis2_essential_outranks_important() {
    assert!(Nis2Class::Essential > Nis2Class::Important);
}

// GDPR Art. 4/9: the three category markers carry distinct labels.
#[test]
fn gdpr_categories_have_distinct_labels() {
    assert_eq!(Personal::CATEGORY, "personal");
    assert_eq!(Pseudonymous::CATEGORY, "pseudonymous");
    assert_eq!(Sensitive::CATEGORY, "sensitive");
}

// GDPR Art. 17: the `Erasable` trait surface — a value knows its subject and can
// scrub itself. (The backend fan-out is a later, runtime-tier increment.)
#[test]
fn erasable_trait_surface() {
    struct Record {
        subject: DataSubjectId,
        data: String,
    }

    impl Erasable for Record {
        fn subject_id(&self) -> &DataSubjectId {
            &self.subject
        }
        fn erase(&mut self) {
            self.data.clear();
        }
    }

    let mut record = Record {
        subject: DataSubjectId::new("subject-1"),
        data: "personal data".into(),
    };
    assert_eq!(record.subject_id().as_str(), "subject-1");
    record.erase();
    assert!(record.data.is_empty());
}

// GDPR Art. 5(1)(e): the storage-limitation predicate — data older than the
// policy's max age is expired; clock skew reads as not-expired.
#[test]
fn retention_policy_expiry() {
    fn at_secs(nanos: i128) -> TrustedInstant {
        TrustedInstant::new(
            WallClock::from_nanos(nanos),
            MonotonicNanos::from_nanos(0),
            Traceability::Unverified,
        )
    }

    let policy = RetentionPolicy::new(Duration::from_secs(100));
    let written = at_secs(0);
    let fresh = at_secs(50_000_000_000); // +50s, within the 100s window
    let stale = at_secs(200_000_000_000); // +200s, beyond it

    assert!(!policy.is_expired(fresh, written));
    assert!(policy.is_expired(stale, written));
    // `now` before `written` (clock skew) is not expired.
    assert!(!policy.is_expired(written, stale));
    assert_eq!(policy.max_age(), Duration::from_secs(100));
}
