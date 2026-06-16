//! Compliance proof: trusted time (ADR 0002).
//!
//! Referenced by `docs/compliance.md`:
//!   - DORA Art. 17 — incident timestamps via a trusted, injectable clock.
//!   - MiFID II RTS 25 Art. 1–2 — timestamp granularity.
//!   - MiFID II RTS 25 Art. 2  — clock-divergence bound (the predicate). `[assumed]`, RR-1.
//!   - MiFID II RTS 25 Art. 4  — traceability to UTC self-reported per reading. `[assumed]`, RR-1.
//!
//! The applicable RTS 25 *tier* (1 s / 1 ms / 100 µs) is the product's choice
//! (RR-1); these tests prove the primitive can express and check any tier, not
//! that 100 µs is the target.

use core::time::Duration;
use themelio_foundation::time::{
    Clock, MockClock, MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};

/// Build a reading at `nanos` since the epoch with the given traceability.
fn instant_at(nanos: i128, traceability: Traceability) -> TrustedInstant {
    TrustedInstant::new(
        WallClock::from_nanos(nanos),
        MonotonicNanos::from_nanos(0),
        traceability,
    )
}

fn synced(micros: u64) -> Traceability {
    Traceability::Synced {
        source: SyncSource::Ntp,
        max_divergence: Duration::from_micros(micros),
    }
}

// DORA Art. 17: time is read through an injectable Clock, so incident
// timestamps are deterministic and testable rather than wall-clock-dependent.
#[test]
fn clock_is_injectable_and_returns_dictated_reading() {
    let reading = instant_at(1_700_000_000_000_000_000, synced(50));
    let clock = MockClock::new(reading);
    assert_eq!(clock.now(), reading);

    let mut clock = clock;
    let later = instant_at(1_700_000_000_000_001_000, synced(50));
    clock.set(later);
    assert_eq!(clock.now(), later);
}

// RTS 25 Art. 1–2: the reading resolves to nanoseconds, finer than the
// strictest regulated tier (1 µs), so two readings 1 ns apart are distinct and
// correctly ordered.
#[test]
fn nanosecond_granularity_is_representable() {
    let a = WallClock::from_nanos(1_700_000_000_000_000_000);
    let b = WallClock::from_nanos(1_700_000_000_000_000_001);
    assert_ne!(a, b);
    assert!(a < b);
    assert_eq!(a.as_nanos(), 1_700_000_000_000_000_000);
    assert_eq!(b.as_nanos(), 1_700_000_000_000_000_001);
}

// RTS 25 Art. 2: an Unverified reading never satisfies any divergence bound —
// the default a caller must explicitly beat.
#[test]
fn unverified_never_satisfies_a_bound() {
    let reading = instant_at(0, Traceability::Unverified);
    assert!(!reading.traceable_within(Duration::from_secs(1)));
    assert!(!reading.traceable_within(Duration::from_micros(100)));
    assert_eq!(reading.traceability.max_divergence(), None);
    assert!(!reading.traceability.is_synced());
}

// RTS 25 Art. 2: the divergence predicate accepts a reading at or under the
// asserted bound and rejects one over it. Boundary is inclusive.
#[test]
fn synced_reading_checked_against_bound() {
    let reading = instant_at(0, synced(50));
    assert!(reading.traceable_within(Duration::from_micros(100))); // under
    assert!(reading.traceable_within(Duration::from_micros(50))); // exactly
    assert!(!reading.traceable_within(Duration::from_micros(49))); // over
    assert_eq!(
        reading.traceability.max_divergence(),
        Some(Duration::from_micros(50))
    );
}

// RTS 25 Art. 2: the same primitive expresses every tier — the product picks
// which one applies (RR-1). A 500 µs reading fails the 100 µs HFT ceiling but
// passes the 1 ms and 1 s tiers.
#[test]
fn primitive_expresses_every_rts25_tier() {
    let reading = instant_at(0, synced(500));
    assert!(!reading.traceable_within(Duration::from_micros(100))); // HFT tier
    assert!(reading.traceable_within(Duration::from_millis(1))); // gw>1ms tier
    assert!(reading.traceable_within(Duration::from_secs(1))); // RFQ/voice tier
}

// RTS 25 Art. 4: every reading self-reports its traceability to UTC, naming
// the disciplining source alongside the bound.
#[test]
fn reading_self_reports_source_and_bound() {
    let reading = instant_at(
        1_700_000_000_000_000_000,
        Traceability::Synced {
            source: SyncSource::Gnss,
            max_divergence: Duration::from_nanos(250),
        },
    );
    match reading.traceability {
        Traceability::Synced {
            source,
            max_divergence,
        } => {
            assert_eq!(source, SyncSource::Gnss);
            assert_eq!(max_divergence, Duration::from_nanos(250));
        }
        _ => panic!("expected a synced reading"),
    }
}

// Monotonic readings support intra-chain anomaly detection via checked
// subtraction: a forward step yields a duration; a backward step yields None
// (a clock anomaly) rather than panicking or wrapping.
#[test]
fn monotonic_difference_is_checked() {
    let earlier = MonotonicNanos::from_nanos(1_000);
    let later = MonotonicNanos::from_nanos(4_000);
    assert_eq!(
        later.checked_duration_since(earlier),
        Some(Duration::from_nanos(3_000))
    );
    assert_eq!(earlier.checked_duration_since(later), None);
}
