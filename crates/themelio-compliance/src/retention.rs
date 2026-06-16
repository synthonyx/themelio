//! Storage-limitation retention policy (ADR 0010).

use core::time::Duration;

use themelio_foundation::time::TrustedInstant;

/// A storage-limitation policy: personal data is kept no longer than `max_age`
/// (GDPR Art. 5(1)(e)). The duration is the consuming product's choice; the
/// spine carries the value and the expiry predicate, not a sweep schedule.
///
/// `#[non_exhaustive]`: a future dimension (e.g. whether expiry tombstones or
/// hard-erases) will arrive via an additional constructor that defaults it, not
/// by widening [`new`](RetentionPolicy::new) — so the surface stays scalar and
/// `Copy`. A policy that needs collections is product policy, not a spine value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct RetentionPolicy {
    max_age: Duration,
}

impl RetentionPolicy {
    /// Keep data for at most `max_age`. How an expired entry is removed
    /// (tombstone vs hard-erase) is the backend's choice;
    /// `themelio-storage-memory` tombstones it.
    #[must_use]
    pub fn new(max_age: Duration) -> Self {
        Self { max_age }
    }

    /// The maximum age before data is due for removal.
    #[must_use]
    pub fn max_age(&self) -> Duration {
        self.max_age
    }

    /// Whether data written at `written` is expired as of `now` — its age
    /// exceeds `max_age`. Clock skew (`now` before `written`) and arithmetic
    /// overflow read as *not expired*; an age beyond `u128::MAX` nanoseconds
    /// reads as expired. Safe-math throughout (no bare arithmetic).
    ///
    /// The argument order is `(now, written)` — "is it expired *now*, given it
    /// was *written* then":
    ///
    /// ```
    /// use core::time::Duration;
    /// use themelio_compliance::RetentionPolicy;
    /// use themelio_foundation::time::{MonotonicNanos, Traceability, TrustedInstant, WallClock};
    ///
    /// let at = |nanos| {
    ///     TrustedInstant::new(
    ///         WallClock::from_nanos(nanos),
    ///         MonotonicNanos::from_nanos(0),
    ///         Traceability::Unverified,
    ///     )
    /// };
    /// let policy = RetentionPolicy::new(Duration::from_secs(100));
    /// assert!(!policy.is_expired(at(50_000_000_000), at(0))); // 50s old, within 100s
    /// assert!(policy.is_expired(at(200_000_000_000), at(0))); // 200s old, beyond 100s
    /// ```
    #[must_use]
    pub fn is_expired(&self, now: TrustedInstant, written: TrustedInstant) -> bool {
        let now_nanos = now.wall_clock.as_nanos();
        let written_nanos = written.wall_clock.as_nanos();
        match now_nanos.checked_sub(written_nanos) {
            Some(age) if age >= 0 => match u128::try_from(age) {
                Ok(age_nanos) => age_nanos >= self.max_age.as_nanos(),
                Err(_) => true,
            },
            _ => false,
        }
    }
}
