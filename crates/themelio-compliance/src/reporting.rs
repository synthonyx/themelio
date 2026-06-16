//! Regulatory reporting deadline (ADR 0017).

use core::time::Duration;

use themelio_foundation::time::TrustedInstant;

/// A statutory reporting deadline: an obligation reported within `window` of the
/// triggering event (e.g. DORA Art. 19 — a major incident notified within 24h of
/// awareness). The duration is the consuming product's choice, as is the
/// threshold that triggers it (e.g. [`Severity::Critical`](crate::Severity)); the
/// spine carries the value and the overdue predicate, not a notification channel.
///
/// `#[non_exhaustive]`: a future dimension will arrive via an additional
/// constructor that defaults it, not by widening [`new`](ReportingDeadline::new)
/// — so the surface stays scalar and `Copy`. Mirrors
/// [`RetentionPolicy`](crate::RetentionPolicy).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReportingDeadline {
    window: Duration,
}

impl ReportingDeadline {
    /// Report within `window` of the triggering event.
    #[must_use]
    pub fn new(window: Duration) -> Self {
        Self { window }
    }

    /// The window within which the report is due.
    #[must_use]
    pub fn window(&self) -> Duration {
        self.window
    }

    /// Whether a report is overdue as of `now`, for an event detected at
    /// `detected` — its age exceeds `window`. Clock skew (`now` before
    /// `detected`) and arithmetic overflow read as *not overdue*; an age beyond
    /// `u128::MAX` nanoseconds reads as overdue. Safe-math throughout (no bare
    /// arithmetic).
    ///
    /// The boundary is **inclusive of the deadline**: at exactly `window`
    /// elapsed the report is still on time (overdue begins strictly *after*), so
    /// this uses `>`. This intentionally differs from
    /// [`RetentionPolicy::is_expired`](crate::RetentionPolicy::is_expired), which
    /// uses `>=` — data kept "no longer than `max_age`" is expired *at* `max_age`,
    /// whereas a report due "within `window`" is still timely *at* `window`.
    ///
    /// A statutory deadline should only be acted on over trusted time; the
    /// product checks [`now.traceable_within(bound)`](TrustedInstant::traceable_within)
    /// before relying on this verdict (the bound is product policy, kept off the
    /// scalar value, consistent with [`RetentionPolicy`](crate::RetentionPolicy)).
    ///
    /// The argument order is `(now, detected)` — "is it overdue *now*, given it
    /// was *detected* then":
    ///
    /// ```
    /// use core::time::Duration;
    /// use themelio_compliance::ReportingDeadline;
    /// use themelio_foundation::time::{MonotonicNanos, Traceability, TrustedInstant, WallClock};
    ///
    /// let at = |nanos| {
    ///     TrustedInstant::new(
    ///         WallClock::from_nanos(nanos),
    ///         MonotonicNanos::from_nanos(0),
    ///         Traceability::Unverified,
    ///     )
    /// };
    /// // DORA Art. 19: report a major incident within 24 hours.
    /// let deadline = ReportingDeadline::new(Duration::from_secs(24 * 60 * 60));
    /// let twelve_h = 12 * 60 * 60 * 1_000_000_000;
    /// let thirty_h = 30 * 60 * 60 * 1_000_000_000;
    /// assert!(!deadline.is_overdue(at(twelve_h), at(0))); // 12h in, still on time
    /// assert!(deadline.is_overdue(at(thirty_h), at(0))); // 30h in, overdue
    /// ```
    #[must_use]
    pub fn is_overdue(&self, now: TrustedInstant, detected: TrustedInstant) -> bool {
        let now_nanos = now.wall_clock.as_nanos();
        let detected_nanos = detected.wall_clock.as_nanos();
        match now_nanos.checked_sub(detected_nanos) {
            Some(age) if age >= 0 => match u128::try_from(age) {
                Ok(age_nanos) => age_nanos > self.window.as_nanos(),
                Err(_) => true,
            },
            _ => false,
        }
    }
}
