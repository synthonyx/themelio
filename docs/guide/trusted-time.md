# Trusted time

A timestamp on its own is a claim with no warranty. "This happened at
12:00:00.000Z" means nothing for compliance unless you also know *how far that
reading might be from true UTC* — which is exactly what MiFID II RTS 25
regulates, and exactly what a bare `u64` cannot tell you. Themelio's time
primitive carries that bound with it, so a clock that does not know how good it
is has to say so.

## The reading is a `TrustedInstant`

You never read a bare timestamp from Themelio. You read a `TrustedInstant`,
which is three things together:

```rust
pub struct TrustedInstant {
    pub wall_clock: WallClock,        // nanos since the Unix epoch (UTC)
    pub monotonic: MonotonicNanos,    // session-relative; for anomaly detection
    pub traceability: Traceability,   // how far wall_clock might be from UTC
}
```

`WallClock` is a newtype over `i128` nanoseconds. It implements no arithmetic
operators — there is no `+` on a timestamp — so you cannot silently overflow or
mix a duration into an instant by accident. Read it with `as_nanos()`, build one
with `from_nanos()`. `MonotonicNanos` is session-relative (boot- or
process-relative): it is only meaningful *within one run*, used to detect a
clock that went backwards inside a single audit chain. Comparing monotonic
readings across process restarts is meaningless, and a future epoch marker will
make that a type error; for now, just don't.

The load-bearing field is `traceability`:

```rust
pub enum Traceability {
    Unverified,
    Synced { source: SyncSource, max_divergence: Duration },
}
```

`Unverified` is the honest default a clock must explicitly beat: no
synchronisation guarantee, no bound. `Synced` carries the disciplining `source`
(NTP, PTP, GNSS, a hardware reference) and `max_divergence` — the estimated
upper bound on the distance from true UTC. The `source` is a label; the
`max_divergence` is what compliance actually cares about. Both `Traceability`
and `SyncSource` are `#[non_exhaustive]`, so match them with a wildcard arm —
new sources and a future witnessed-time variant will land.

## Reading time through a `Clock`

Time always comes through the `Clock` port, never `std::time::SystemTime::now()`
(the workspace clippy `disallowed-methods` lint blocks the direct call). The
port is one synchronous method:

```rust
pub trait Clock {
    fn now(&self) -> TrustedInstant;
}
```

On a hosted Linux service, the implementation is `SystemClock` from
`themelio-runtime`'s `clock` module:

```rust
use themelio_runtime::clock::SystemClock;
use themelio_foundation::time::Clock;

let clock = SystemClock::new();      // labels its source NTP — the chrony/ntpd case
let now = clock.now();
```

`SystemClock` reads `CLOCK_REALTIME` for the wall-clock value and
`CLOCK_MONOTONIC` for the monotonic reading. It does *not* trust itself blindly:
it derives `traceability` from the kernel's own NTP discipline via `adjtimex`,
reading `maxerror` as the divergence bound. If the kernel reports the clock is
not synchronised — `STA_UNSYNC` set, `TIME_ERROR`, or a `maxerror` of 16 seconds
or more — `SystemClock` reports `Unverified` rather than inventing a precision it
does not have. That honesty is the whole point: a service's audit evidence is
trustworthy precisely because the clock refuses to overstate itself.

`SystemClock::new()` labels its source `Ntp`. If the host is disciplined by PTP
or a GNSS reference instead, declare it — the label changes, the *measured*
bound does not:

```rust
use themelio_foundation::time::SyncSource;
let clock = SystemClock::with_source(SyncSource::Ptp);
```

`SystemClock` is Linux-only for v1: `adjtimex` is the canonical Linux
clock-quality interface, and other operating systems are deferred. An EOS kernel
adapter satisfies the same `Clock` port from the RTC and CLINT instead — the
vocabulary is identical, the plumbing is not.

## Asserting a bound

The reason to carry `max_divergence` is so a regulatory obligation becomes a
predicate you can check. `Traceability::within(bound)` is the RTS 25 divergence
predicate at the reading level:

```rust
use core::time::Duration;

// MiFID RTS 25's strictest tier is 100µs. Is this reading good enough?
if now.traceable_within(Duration::from_micros(100)) {
    // proceed: the clock is Synced and within 100µs of UTC
}
```

An `Unverified` reading never satisfies any bound — that is by design. Note what
the predicate does *not* decide: *which* tier applies (1 s, 1 ms, 100 µs) is the
consuming product's policy, not the spine's. The spine answers only "is this
reading within the bound you asserted?". Choosing the bound is your regulation's
job; honouring it is the clock's.

## Testing without a real clock

Divergence logic should be unit-testable without waiting on a real time source,
so the spine ships `MockClock` as a *supported* test double — not feature-gated,
because the spine's own compliance tests depend on it under a plain `cargo test`.
It returns whatever reading you dictate:

```rust
use themelio_foundation::time::{
    Clock, MockClock, MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};
use core::time::Duration;

let instant = TrustedInstant::new(
    WallClock::from_nanos(1_700_000_000_000_000_000),
    MonotonicNanos::from_nanos(0),
    Traceability::Synced { source: SyncSource::Ntp, max_divergence: Duration::from_micros(50) },
);
let clock = MockClock::new(instant);

assert!(clock.now().traceable_within(Duration::from_micros(100)));
```

`set()` updates the reading mid-test, so you can drive a sequence of instants
through whatever logic consumes them — including the audit chain, which is the
next chapter.

The decision behind all of this — why time lives in the spine, why the bound is
the primitive rather than the mechanism, and what is deferred — is recorded in
[ADR 0002](../adr/0002-trusted-time-in-spine.md).
