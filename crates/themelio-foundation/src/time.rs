//! Trusted time (ADR 0002).
//!
//! The spine does not hand out a bare timestamp. A reading is a
//! [`TrustedInstant`], whose load-bearing field is its [`Traceability`] — *how
//! far the reading might be from true UTC*. That is what MiFID II RTS 25
//! regulates and what both a hosted service and a kernel can honestly
//! self-report. Time is read only through the [`Clock`] port; a hosted
//! `SystemClock`, an EOS kernel adapter, and [`MockClock`] all satisfy it.
//!
//! The bound is a [`core::time::Duration`]. The newtypes [`WallClock`] and
//! [`MonotonicNanos`] wrap their integers privately and expose safe accessors
//! only — they implement no arithmetic operators, so there is no bare integer
//! arithmetic on a timestamp.

use core::time::Duration;

/// Wall-clock time, nanoseconds since the Unix epoch (UTC).
///
/// A newtype so a timestamp carries no bare arithmetic; `i128` so there is no
/// near-term overflow horizon. The inner value is private and reachable only
/// through [`WallClock::as_nanos`]; the type deliberately implements no
/// `core::ops` arithmetic traits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WallClock(i128);

impl WallClock {
    /// Construct from nanoseconds since the Unix epoch (UTC).
    ///
    /// The range is intentionally unconstrained — negative (pre-epoch) and
    /// far-future values are representable. Constraining the range is policy,
    /// not a property of a mechanism-neutral timestamp primitive.
    #[must_use]
    pub const fn from_nanos(nanos: i128) -> Self {
        Self(nanos)
    }

    /// Nanoseconds since the Unix epoch (UTC).
    ///
    /// The reading is stored at nanosecond resolution — finer than any RTS 25
    /// granularity tier (the strictest is 1 µs), so the granularity obligation
    /// is satisfiable by construction.
    #[must_use]
    pub const fn as_nanos(self) -> i128 {
        self.0
    }
}

/// A session-relative monotonic reading, in nanoseconds.
///
/// Boot/process-relative for v1 and used only for intra-chain anomaly
/// detection — a monotonic *epoch* marker that would make cross-epoch
/// comparison a type error is deferred (ADR 0002, RR-5). Comparing two
/// readings from *different* sessions is therefore meaningless; the type does
/// not currently prevent it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonotonicNanos(u64);

impl MonotonicNanos {
    /// Construct from a session-relative nanosecond count.
    #[must_use]
    pub const fn from_nanos(nanos: u64) -> Self {
        Self(nanos)
    }

    /// The session-relative nanosecond count.
    #[must_use]
    pub const fn as_nanos(self) -> u64 {
        self.0
    }

    /// The elapsed [`Duration`] since an `earlier` reading in the **same**
    /// session, or `None` if `earlier` is not actually earlier (a monotonic
    /// anomaly). Uses checked subtraction; never panics or wraps.
    #[must_use]
    pub fn checked_duration_since(self, earlier: Self) -> Option<Duration> {
        self.0.checked_sub(earlier.0).map(Duration::from_nanos)
    }
}

/// The disciplining source a [`Traceability::Synced`] reading attributes its
/// bound to. The label is metadata; the bound is what is load-bearing.
///
/// `#[non_exhaustive]`: more sources (and `Authority`, currently reserved) will
/// land, so consumers must keep a wildcard arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SyncSource {
    /// Network Time Protocol.
    Ntp,
    /// Precision Time Protocol (IEEE 1588).
    Ptp,
    /// A global navigation satellite system (e.g. GPS/Galileo).
    Gnss,
    /// A local hardware reference with a vendor-datasheet bound.
    Hardware,
    /// A trusted timestamping authority (RFC 3161). Reserved — not built for
    /// v1; it is a witnessed-time proof model, not a local-clock divergence
    /// (ADR 0002, RR-5).
    Authority,
}

/// How far a reading might be from true UTC.
///
/// This is the regulatorily load-bearing field: a *bound*, not a mechanism.
/// [`Unverified`](Traceability::Unverified) is the default a caller must
/// explicitly beat.
///
/// `#[non_exhaustive]`: a future witnessed-time / attestation model may add a
/// variant, so consumers must keep a wildcard arm. (The `Synced` variant itself
/// stays exhaustive — it must remain constructible by every `Clock` impl.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Traceability {
    /// No synchronisation guarantee. Carries no divergence bound.
    Unverified,
    /// Disciplined by `source`, estimated within `max_divergence` of true UTC.
    Synced {
        /// The disciplining source the bound is attributed to.
        source: SyncSource,
        /// The estimated maximum divergence from true UTC.
        max_divergence: Duration,
    },
}

impl Traceability {
    /// The estimated maximum divergence from true UTC, or `None` if the
    /// reading carries no synchronisation guarantee.
    #[must_use]
    pub const fn max_divergence(self) -> Option<Duration> {
        match self {
            Traceability::Unverified => None,
            Traceability::Synced { max_divergence, .. } => Some(max_divergence),
        }
    }

    /// Whether the reading carries any synchronisation guarantee at all.
    #[must_use]
    pub const fn is_synced(self) -> bool {
        matches!(self, Traceability::Synced { .. })
    }

    /// The RTS 25 divergence predicate at the reading level: `true` iff the
    /// reading is [`Synced`](Traceability::Synced) within `bound` of true UTC.
    ///
    /// An [`Unverified`](Traceability::Unverified) reading never satisfies any
    /// bound. The *bound itself* — the applicable RTS 25 tier (1 s / 1 ms /
    /// 100 µs) — is the consuming product's choice (RR-1); this predicate only
    /// answers "is this reading within the bound you assert?".
    #[must_use]
    pub fn within(self, bound: Duration) -> bool {
        match self {
            Traceability::Unverified => false,
            Traceability::Synced { max_divergence, .. } => max_divergence <= bound,
        }
    }
}

/// A time reading: wall-clock value, a session-relative monotonic reading, and
/// the [`Traceability`] that says how far the wall-clock value might be from
/// true UTC. Embedding this in an audit entry makes every entry carry its own
/// trust level by construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TrustedInstant {
    /// Wall-clock time, nanoseconds since the Unix epoch (UTC).
    pub wall_clock: WallClock,
    /// A session-relative monotonic reading (intra-chain anomaly detection).
    pub monotonic: MonotonicNanos,
    /// How far `wall_clock` might be from true UTC.
    pub traceability: Traceability,
}

impl TrustedInstant {
    /// Assemble a reading from its parts.
    #[must_use]
    pub const fn new(
        wall_clock: WallClock,
        monotonic: MonotonicNanos,
        traceability: Traceability,
    ) -> Self {
        Self {
            wall_clock,
            monotonic,
            traceability,
        }
    }

    /// The RTS 25 divergence predicate for this reading: `true` iff it is
    /// [`Synced`](Traceability::Synced) within `bound`. See
    /// [`Traceability::within`].
    #[must_use]
    pub fn traceable_within(self, bound: Duration) -> bool {
        self.traceability.within(bound)
    }
}

/// The trusted-time port. The *definition* is in the spine; implementations
/// (`SystemClock` reading its bound from `adjtimex`, an EOS kernel adapter,
/// [`MockClock`]) live with their consumer. Synchronous by law — the spine
/// carries no `async`.
pub trait Clock {
    /// The current reading.
    fn now(&self) -> TrustedInstant;
}

/// A [`Clock`] that returns a caller-dictated [`TrustedInstant`], so
/// divergence logic is host-unit-testable without a real time source.
///
/// A **supported** test utility, deliberately part of the default public
/// surface: downstream test suites (a hosted service's, the EOS kernel's) drive
/// divergence-checking logic through it. It is not feature-gated, because the
/// spine's own load-bearing compliance tests depend on it under a plain
/// `cargo test`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MockClock {
    instant: TrustedInstant,
}

impl MockClock {
    /// A clock that always reports `instant`.
    #[must_use]
    pub const fn new(instant: TrustedInstant) -> Self {
        Self { instant }
    }

    /// Set the reading returned by subsequent [`Clock::now`] calls.
    pub fn set(&mut self, instant: TrustedInstant) {
        self.instant = instant;
    }
}

impl Clock for MockClock {
    fn now(&self) -> TrustedInstant {
        self.instant
    }
}
