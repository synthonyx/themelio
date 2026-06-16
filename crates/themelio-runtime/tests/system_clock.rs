#![cfg(feature = "clock")]

//! Behavioural tests for the hosted `SystemClock`.
//!
//! Not a `compliance_*` matrix test: the trusted-time compliance properties are
//! proven against the spine primitive in
//! `themelio-foundation/tests/compliance_time.rs`. These confirm the hosted
//! implementation reads the OS honestly. They are environment-tolerant — a CI
//! runner's clock is often undisciplined, so `Unverified` is an acceptable
//! outcome; what must hold is that the reading is *self-consistent*.

use themelio_foundation::time::{Clock, SyncSource, Traceability};

use themelio_runtime::clock::SystemClock;

#[test]
fn now_returns_a_positive_wallclock() {
    let clock = SystemClock::new();
    let reading = clock.now();
    // Any real post-epoch wall clock is well past zero.
    assert!(reading.wall_clock.as_nanos() > 0);
}

#[test]
fn monotonic_is_non_decreasing() {
    let clock = SystemClock::new();
    let first = clock.now().monotonic;
    let second = clock.now().monotonic;
    assert!(second >= first);
}

#[test]
fn traceability_is_honest_and_bounded() {
    let clock = SystemClock::new();
    match clock.now().traceability {
        // A disciplined clock: the measured bound must be under the 16 s
        // unsynchronised sentinel, and the source is the declared NTP label.
        Traceability::Synced {
            source,
            max_divergence,
        } => {
            assert_eq!(source, SyncSource::Ntp);
            assert!(max_divergence < std::time::Duration::from_secs(16));
        }
        // An undisciplined CI clock (`Unverified`) — or a future variant — is
        // an honest, acceptable outcome carrying no false bound.
        _ => {}
    }
}

#[test]
fn declared_source_is_carried_when_synced() {
    let clock = SystemClock::with_source(SyncSource::Gnss);
    if let Traceability::Synced { source, .. } = clock.now().traceability {
        assert_eq!(source, SyncSource::Gnss);
    }
}
