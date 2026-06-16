# ADR 0002 — Trusted time in the spine

- Status: accepted
- Date: 2026-06-08

## Context

The previous design carried time as a bare timestamp behind a `TimeSource`
port. Two problems. First, a bare timestamp says nothing about how trustworthy
it is — yet MiFID II RTS 25 regulates exactly that: the maximum divergence of a
timestamp from UTC. Second, EOS independently modelled time with an attestation
(it must, since under QEMU its clock is meaningless), proving the richer model
is needed at both ends of the stack. Naming the *mechanism* ("synced via NTP")
answers the wrong question; what a regulator and a self-reporting service both
care about is *how far this reading might be from true UTC*.

## Decision

Replace the bare timestamp with `TrustedInstant`, defined in the spine
(`themelio-foundation::time`), `no_std`, with safe-math newtypes:

```rust
pub struct WallClock(i128);          // nanos since Unix epoch (UTC); no impl Add
pub struct MonotonicNanos(u64);      // session-relative
pub enum Traceability {
    Unverified,
    Synced { source: SyncSource, max_divergence: Duration },
}
pub enum SyncSource { Ntp, Ptp, Gnss, Hardware, Authority }
pub struct TrustedInstant { wall_clock: WallClock, monotonic: MonotonicNanos, traceability: Traceability }
pub trait Clock { fn now(&self) -> TrustedInstant; }
```

The load-bearing field is `Traceability` — a *bound*, not a mechanism. The port
is renamed `TimeSource` → `Clock` to converge with EOS's vocabulary.
`TrustedInstant` is embedded in `AuditEntry`, so every entry records how much to
trust its own clock, and a MiFID-style check becomes a predicate over the audit
chain (`Synced { max_divergence <= 100µs }`). Hosted `SystemClock` reads its
bound from `ntp_adjtime`'s `maxerror`; the EOS adapter stamps `Unverified` under
QEMU and `Synced { Gnss/Ptp, … }` only on blessed hardware; `MockClock` returns
test-dictated values.

## Consequences

- One time abstraction serves a QEMU kernel and a trading service honestly:
  both can answer "how wrong might this be?".
- Deferred, documented now: a monotonic *epoch* marker making cross-epoch
  comparison a type error (for v1, monotonic is session-relative, used only for
  intra-chain anomaly detection); `SyncSource::Authority` (RFC 3161
  cryptographic timestamping — the enum variant exists so the type doesn't
  break later, but it is not built for v1); and a note that nanos-since-epoch
  inherits Unix leap-second smearing — a known representational choice.
- The `SyncSource`-to-`max_divergence` mechanics are specified in
  *Implementation* below — resolved as a best-judgment design, not left open.
  The remaining provisional points (the `maxerror` interpretation, native
  PTP/GNSS bound reading, and the three deferrals above) are tracked for
  end-of-project confirmation in `docs/review-register.md` (RR-4, RR-5).

## Implementation — deriving the bound

The `Traceability` *vocabulary* is in the spine; the code that *derives* a bound
lives in the **runtime tier** (it needs `libc`/syscalls), never in the
dependency-free spine. Each `Clock` implementation answers "how wrong might this
be?" with the best mechanism available to it:

| `SyncSource` | How the hosted/adapter impl derives `max_divergence` |
|---|---|
| `Ntp` | Hosted `SystemClock` calls `adjtimex`/`ntp_adjtime` and reads `timex.maxerror` (µs) — the kernel's conservative upper bound, which grows at the max drift rate between disciplines, i.e. it already *is* a max-divergence estimate. |
| `Ptp` / `Gnss` | When the system clock is PTP- or GNSS-disciplined (e.g. via `phc2sys`), the same `adjtimex` path applies and the operator labels the `source` accordingly. Reading the PTP servo offset natively is a refinement (RR-4). |
| `Hardware` | A static vendor-datasheet bound injected by the adapter (e.g. EOS on blessed hardware) — no runtime query. |
| `Authority` | Reserved, not built for v1 — a different model (RFC 3161 proof of a witnessed time), not a local-clock divergence. |

The hosted rule, concretely: if `status & STA_UNSYNC` is set, the call fails, or
`maxerror` ≥ 16 s (the kernel's unsynchronised sentinel) → `Unverified`;
otherwise `Synced { source, max_divergence: Duration::from_micros(maxerror) }`.
The `source` label is operator-declared metadata (`Ntp` by default); the *bound*
is measured, not asserted. The EOS adapter stamps `Unverified` under QEMU and a
`Hardware`/`Gnss`/`Ptp` bound only where a real disciplined source exists.

This keeps the honesty property intact end to end: a service with an
undisciplined clock reports `Unverified` and its audit evidence says so, rather
than silently claiming a precision it does not have.
