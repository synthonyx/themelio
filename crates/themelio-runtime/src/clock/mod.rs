//! Themelio runtime-tier hosted clock.
//!
//! [`SystemClock`](crate::clock::SystemClock) implements the spine's
//! [`Clock`](themelio_foundation::time::Clock) port (ADR 0002): it reads
//! wall-clock and monotonic time from the OS and derives its
//! [`Traceability`](themelio_foundation::time::Traceability) bound from the
//! kernel's NTP discipline via `adjtimex` (`maxerror`), per RR-4. An
//! undisciplined clock honestly reports `Unverified` rather than claiming a
//! precision it does not have — the property that lets a service's audit
//! evidence be trusted.
//!
//! Linux-only for v1: `adjtimex` is the canonical Linux clock-quality
//! interface. macOS/Windows hosts are deferred (RR-4 (c)).

mod system;

pub use system::SystemClock;
