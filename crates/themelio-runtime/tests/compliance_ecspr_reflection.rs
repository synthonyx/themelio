//! Compliance proof: ECSPR precontractual reflection period (Art. 22) `[assumed]`.
//!
//! Referenced by `docs/compliance.md`: the time-bounded withdrawal right is a
//! `TrustedInstant`-stamped, divergence-bounded deadline over the spine's
//! trusted-time primitives. The *window length* and *enforcement* are product
//! policy — this proves the kit's time primitives support a divergence-bounded
//! statutory deadline. No kit type is added. RR-3 tracks the assumed mapping.

use std::time::Duration;

use themelio_foundation::time::{
    MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};

const SECOND_NANOS: i128 = 1_000_000_000;
const DAY_SECS: i128 = 86_400;
/// ECSPR Art. 22: a 4-calendar-day reflection period.
const REFLECTION_PERIOD_SECS: i128 = 345_600;

fn at(secs: i128, traceability: Traceability) -> TrustedInstant {
    TrustedInstant::new(
        WallClock::from_nanos(secs.saturating_mul(SECOND_NANOS)),
        MonotonicNanos::from_nanos(0),
        traceability,
    )
}

fn synced() -> Traceability {
    Traceability::Synced {
        source: SyncSource::Ntp,
        max_divergence: Duration::from_micros(50),
    }
}

/// Whether withdrawal is still allowed: `now` must be trusted to within `bound`
/// of UTC, and not past `start + REFLECTION_PERIOD`. Safe-math throughout; the
/// window is product policy over the spine's `TrustedInstant`.
fn withdrawal_allowed(start: TrustedInstant, now: TrustedInstant, bound: Duration) -> bool {
    // A clock whose divergence is not bounded cannot enforce a statutory deadline.
    if !now.traceable_within(bound) {
        return false;
    }
    let period_nanos = REFLECTION_PERIOD_SECS.saturating_mul(SECOND_NANOS);
    let deadline = start.wall_clock.as_nanos().saturating_add(period_nanos);
    now.wall_clock.as_nanos() <= deadline
}

#[test]
fn within_window_allows_withdrawal() {
    let start = at(1_000_000, synced());
    let now = at(1_000_000_i128.saturating_add(DAY_SECS), synced()); // +1 day
    assert!(withdrawal_allowed(start, now, Duration::from_secs(1)));
}

#[test]
fn past_deadline_closes_the_window() {
    let start = at(1_000_000, synced());
    let now = at(
        1_000_000_i128.saturating_add(DAY_SECS.saturating_mul(5)),
        synced(),
    ); // +5 days, past the 4-day window
    assert!(!withdrawal_allowed(start, now, Duration::from_secs(1)));
}

#[test]
fn untrusted_time_cannot_enforce_the_window() {
    let start = at(1_000_000, synced());
    // Within the window by wall-clock, but the reading is divergence-unbounded.
    let now = at(
        1_000_000_i128.saturating_add(DAY_SECS),
        Traceability::Unverified,
    );
    assert!(!withdrawal_allowed(start, now, Duration::from_secs(1)));
}
