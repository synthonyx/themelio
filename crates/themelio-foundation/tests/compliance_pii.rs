//! Compliance proof: `Pii<T, C>` (ADR 0008).
//!
//! Referenced by `docs/compliance.md`:
//!   - GDPR Art. 4(1) / 4(5) / 9 — personal-data categories carried in the type.
//!   - ISO 27001 A.5.34 — personal data is redacted in logs.

use themelio_foundation::pii::{Pii, PiiCategory};

struct TestCategory;

impl PiiCategory for TestCategory {
    const CATEGORY: &'static str = "test-category";
}

// GDPR Art. 9 / ISO A.5.34: Debug shows the category, never the value.
#[test]
fn debug_shows_category_and_redacts_value() {
    let pii: Pii<String, TestCategory> = Pii::new("alice@example.com".into());
    let rendered = format!("{pii:?}");
    assert_eq!(rendered, "Pii<test-category>(<redacted>)");
    assert!(!rendered.contains("alice"));
}

// The category rides in the type and is reachable as a label; the value is
// reachable only through the explicit accessors.
#[test]
fn category_label_and_access() {
    let pii: Pii<u64, TestCategory> = Pii::new(7);
    assert_eq!(pii.category(), "test-category");
    assert_eq!(*pii.get(), 7);
    assert_eq!(pii.into_inner(), 7);
}

// ADR 0008: serde is transparent — the category lives in the type, not the
// serialised bytes — so `Pii<T, C>` round-trips as a bare `T`.
#[cfg(feature = "serde")]
#[test]
fn serde_round_trip_is_transparent() {
    let pii: Pii<u64, TestCategory> = Pii::new(99);
    let json = serde_json::to_string(&pii).expect("serialize");
    assert_eq!(json, "99", "category must not appear in the wire bytes");

    let back: Pii<u64, TestCategory> = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(*back.get(), 99);
}
