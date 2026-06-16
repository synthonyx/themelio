//! The hosted `SystemClock` and the OS/kernel reads it is built from.

use std::time::Duration;

use themelio_foundation::time::{
    Clock, MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};

const NANOS_PER_SEC_I128: i128 = 1_000_000_000;
const NANOS_PER_SEC_U64: u64 = 1_000_000_000;

/// The kernel's unsynchronised sentinel: a `maxerror` at or above 16 s means
/// the clock is not meaningfully disciplined (ADR 0002 / RR-4).
const UNSYNC_MAXERROR_MICROS: i64 = 16_000_000;

/// A hosted [`Clock`] backed by the OS clock and the kernel's NTP discipline.
///
/// `now()` reads `CLOCK_REALTIME` for the wall-clock value, `CLOCK_MONOTONIC`
/// for the session-relative monotonic reading, and `adjtimex` for the
/// divergence bound. The bound is always *measured* from the kernel; the
/// [`SyncSource`] label is operator-declared metadata (RR-4).
#[derive(Debug, Clone, Copy)]
pub struct SystemClock {
    source: SyncSource,
}

impl SystemClock {
    /// A clock labelling its synchronisation source as [`SyncSource::Ntp`] —
    /// the common case for a host disciplined by `ntpd`/`chrony`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            source: SyncSource::Ntp,
        }
    }

    /// A clock that labels its source explicitly — e.g. [`SyncSource::Ptp`] or
    /// [`SyncSource::Gnss`] when the system clock is so disciplined. The label
    /// does not affect the measured bound, only what a `Synced` reading
    /// attributes it to.
    #[must_use]
    pub fn with_source(source: SyncSource) -> Self {
        Self { source }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> TrustedInstant {
        TrustedInstant::new(
            WallClock::from_nanos(read_clock_nanos_i128(libc::CLOCK_REALTIME)),
            MonotonicNanos::from_nanos(read_monotonic_nanos()),
            read_traceability(self.source),
        )
    }
}

/// Read `clock_id` and return nanoseconds since its epoch as `i128`. Saturating
/// (never panics); returns 0 if the syscall fails.
fn read_clock_nanos_i128(clock_id: libc::clockid_t) -> i128 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `clock_gettime` writes through the pointer to `ts`, which we own
    // and have fully initialised. We read `ts` only after confirming the return
    // value is 0; on failure its contents are unspecified and we never read them.
    let ret = unsafe { libc::clock_gettime(clock_id, &mut ts) };
    if ret != 0 {
        return 0;
    }
    i128::from(ts.tv_sec)
        .saturating_mul(NANOS_PER_SEC_I128)
        .saturating_add(i128::from(ts.tv_nsec))
}

/// Read `CLOCK_MONOTONIC` as `u64` nanoseconds (session-relative). Saturating;
/// returns 0 on failure.
fn read_monotonic_nanos() -> u64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: as in `read_clock_nanos_i128` — `ts` is owned and initialised,
    // and read only after the return value is confirmed 0. `CLOCK_MONOTONIC` is
    // always available on Linux.
    let ret = unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    if ret != 0 {
        return 0;
    }
    let secs = u64::try_from(ts.tv_sec).unwrap_or(0);
    let nsec = u64::try_from(ts.tv_nsec).unwrap_or(0);
    secs.saturating_mul(NANOS_PER_SEC_U64).saturating_add(nsec)
}

/// Derive the [`Traceability`] bound from the kernel's NTP state (RR-4).
///
/// Returns `Unverified` if the `adjtimex` call fails, the kernel reports
/// `TIME_ERROR`, the `STA_UNSYNC` status bit is set, or `maxerror` is at/above
/// the 16 s unsynchronised sentinel. Otherwise the bound is
/// `Synced { source, max_divergence: maxerror µs }` — `maxerror` is the
/// kernel's conservative upper bound on divergence from UTC, i.e. already a
/// max-divergence estimate.
fn read_traceability(source: SyncSource) -> Traceability {
    // SAFETY: `adjtimex` with `modes == 0` only *reads* kernel time state into
    // `buf`. A zeroed `timex` is a valid initial value (it is an all-integer
    // struct and `modes == 0` requests no modification). The return value and
    // status are checked before the fields are trusted.
    let mut buf: libc::timex = unsafe { core::mem::zeroed() };
    let ret = unsafe { libc::adjtimex(&mut buf) };

    if ret < 0 || ret == libc::TIME_ERROR {
        return Traceability::Unverified;
    }
    if buf.status & libc::STA_UNSYNC != 0 {
        return Traceability::Unverified;
    }
    if buf.maxerror >= UNSYNC_MAXERROR_MICROS {
        return Traceability::Unverified;
    }
    match u64::try_from(buf.maxerror) {
        Ok(micros) => Traceability::Synced {
            source,
            max_divergence: Duration::from_micros(micros),
        },
        Err(_) => Traceability::Unverified,
    }
}
