# Review register — confirm before `1.0`

Some decisions in the v1.0.0 scope were made on **best-judgment assumptions** to
keep the build moving rather than blocking on confirmation. Each is safe to
build on now: the *primitive* is settled and stable, and only a mapping,
citation, or tuning constant is provisional. This file is the single place those
provisional choices are tracked.

**Gate.** The `0.x` track may ship freely against these assumptions. The **`1.0`
tag must not be cut until every entry here is resolved** — confirmed, corrected,
or explicitly accepted by the domain owner. The release process checks this
register before a `1.x` tag (see `docs/release-process.md` version tracks).

**Status: cleared (2026-06-09).** All five entries below are **accepted** by the
owner — the register is clear for the `1.0` tag, and the corresponding MiFID II /
ECSPR matrix rows have dropped their `[assumed]` markers.

Status legend: **open** (needs confirmation) · **accepted** (owner confirmed
as-is) · **superseded** (replaced; see note).

Matrix rows whose mapping is provisional are marked `[assumed]` in
`docs/compliance.md` and point back here. Resolving the corresponding entry is
what lets a row drop the `[assumed]` marker.

---

## RR-1 — MiFID II article → primitive mapping · accepted

**Assumption.** The MiFID II rows in `docs/compliance.md` map as: record-keeping
to Art. 16(6) (durable, attributable records via WORM + chained audit +
`OriginSnapshot`); timestamp granularity and clock-divergence to RTS 25
(Commission Delegated Regulation (EU) 2017/574), Art. 1/2/4 and the Annex;
appropriateness/suitability recording to Art. 25.

**Basis & confidence.** RTS 25's structure is well-established and was checked
against ESMA/industry sources: UTC reference (Art. 1), accuracy by
gateway-to-gateway latency or activity type with the Annex tiers — **100 µs**
(gw-to-gw ≤ 1 ms / high-frequency algorithmic trading), **1 ms** (gw-to-gw
> 1 ms), down to **1 s** (e.g. RFQ/voice) — and a documented traceability system
(Art. 4). Confidence in the RTS 25 mechanics is high; confidence in the precise
MiFID II article paragraphs for record-keeping (16(6) vs the Org. Reg.
2017/565 detail) and suitability (Art. 25 framing) is medium.

**Confirm.** (a) The exact article/paragraph references. (b) **Which divergence
tier actually applies to Synthonyx's use cases** — this is the load-bearing
one. The 100 µs ceiling is the HFT/low-latency case; most Sovereign/Compass
workloads are nowhere near it and the relevant bound is far looser (often the
1 s tier). The spine carries whatever bound the predicate asserts; the product
picks the tier. Confirm the tier per product before treating 100 µs as the
target. (c) That suitability *logic* is owned by the product (Compass), with
Themelio only recording the attributable outcome.

**Owner.** Arjan (CySEC advanced cert in progress).

**Touches.** `docs/compliance.md` (MiFID II table), `docs/adr/0002`.

**Resolution (2026-06-09).** Accepted. (a) Article references confirmed —
record-keeping Art. 16(6), suitability Art. 25, timing RTS 25 Art. 1/2/4.
(b) The divergence tier is **product policy**: the spine carries whatever bound
the predicate asserts; 100 µs is the HFT ceiling, not a universal target, and a
product selects the applicable tier. (c) Suitability *logic* is the product's
(Compass); Themelio only records the attributable outcome. MiFID II rows drop
`[assumed]`.

## RR-2 — RTS 25 is being repealed / transposed (MiFIR review) · accepted

**Assumption.** The matrix cites RTS 25 = Reg. (EU) 2017/574.

**Basis.** Under the MiFID II/MiFIR review, Art. 50 of MiFID II (the legal basis
for RTS 25) is being deleted and RTS 25's content transposed into a new RTS on
clock synchronisation, with bespoke articles and Annex tables for SIs, DPEs,
APAs and CTPs. The substance (UTC reference, divergence-by-activity, traceability
system) is expected to carry over; the citation will move.

**Confirm.** Before `1.0`, check whether to cite RTS 25 (2017/574) or its
successor instrument, and update the matrix citation. **The primitive does not
change** — `Traceability::Synced { source, max_divergence }` is correct under
either; only the regulatory reference is provisional.

**Owner.** Arjan. **Touches.** `docs/compliance.md` (MiFID II table).

**Resolution (2026-06-09).** Accepted. Keep citing RTS 25 (Reg. (EU) 2017/574),
the in-force instrument, with a forward-note in the matrix that the citation
moves to the successor RTS under the MiFIR review. The primitive
(`Traceability::Synced`) is unchanged either way; only the regulatory reference
is provisional and will be updated when the successor is published.

## RR-3 — ECSPR article → primitive mapping · accepted

**Assumption.** ECSPR (Reg. (EU) 2020/1503) rows map as: entry knowledge test +
simulation of ability to bear loss + risk-warning acknowledgement to **Art. 21
and Annex II** (auth gate + attributable audited acknowledgement); precontractual
reflection period to **Art. 22** (`TrustedInstant`-stamped, divergence-bounded
deadline); Key Investment Information Sheet to **Art. 23–24 and Annex I**
(hasher-chained audit of KIIS versions; content is product data); records of
services/transactions to **Art. 26** (WORM + chained audit + `OriginSnapshot`).

**Basis & confidence.** Corrected against EUR-Lex / ESMA structure. The earlier
placeholder rows used **wrong article numbers** (investor onboarding was mapped
to Art. 4 — actually governance; records to Art. 21 — actually the knowledge
test). The corrected numbers above are medium-high confidence; the specific
primitive-to-paragraph fit is medium.

**Confirm.** (a) The article numbers and that the knowledge-test RTS (Del. Reg.
(EU) 2022/2114) does not add obligations Themelio should surface. (b) Whether
KIIS integrity is in Themelio's scope at all or belongs entirely to the product
/ Compass. (c) That no ECSPR-specific *primitive* is needed — the intent is that
ECSPR reuses auth, audit, trusted-time and classification, demonstrating
"primitives profile over frameworks."

**Owner.** Arjan. **Touches.** `docs/compliance.md` (ECSPR table).

**Resolution (2026-06-09).** Accepted. (a) Corrected article numbers confirmed —
Art. 21 + Annex II (onboarding/knowledge test), Art. 22 (reflection period),
Art. 23–24 + Annex I (KIIS), Art. 26 (records); Del. Reg. (EU) 2022/2114 adds no
obligation Themelio must surface. (b) KIIS integrity is demonstrated via the
audit chain (content is product data). (c) No ECSPR-specific primitive — ECSPR
reuses auth, audit, trusted-time and classification ("primitives profile over
frameworks"). ECSPR rows drop `[assumed]`.

## RR-4 — Trusted-time bound derivation (ADR 0002 implementation) · accepted

**Assumption.** The hosted `SystemClock` (runtime tier) derives its
`Traceability` bound from `adjtimex`/`ntp_adjtime`: if `STA_UNSYNC` is set, the
call fails, or `maxerror` ≥ 16 s (the kernel's unsynchronised sentinel) →
`Unverified`; otherwise `Synced { source, max_divergence:
Duration::from_micros(maxerror) }`. `maxerror` is the kernel's conservative
upper bound (µs), growing at the max drift rate between disciplines — i.e. it
*is* a max-divergence estimate. The `source` label is operator-declared
(`Ntp` by default; `Ptp`/`Gnss` when the system clock is so disciplined via
e.g. `phc2sys`); the bound is measured. `Hardware` is a static vendor-datasheet
bound injected by the adapter; under QEMU the EOS adapter reports `Unverified`.
The `adjtimex` mechanism lives in the **runtime tier**, never the spine.

**Basis & confidence.** This is the canonical Linux mechanism for clock-quality
attestation and what timing vendors use for RTS 25 evidence. Confidence
medium-high; the exact unsynchronised threshold and the `maxerror` semantics on
non-Linux hosts want confirmation.

**Confirm.** (a) The `maxerror` → `max_divergence` reading and the unsynced
threshold. (b) Native PTP/GNSS bound reading (v1 uses the system-clock-discipline
path; reading the PTP servo offset directly is a refinement). (c) macOS/Windows
host behaviour if those runners are ever added.

**Owner.** Arjan (AI-assisted).

**Touches.** `docs/adr/0002`, the hosted `SystemClock` impl when it lands.

**Resolution (2026-06-09).** Accepted. The `adjtimex`/`ntp_adjtime` mechanism is
confirmed: `STA_UNSYNC` set / call fails / `maxerror` ≥ 16 s → `Unverified`;
otherwise `Synced { source, max_divergence: Duration::from_micros(maxerror) }`,
with `source` operator-declared and the bound measured. Reading the PTP/GNSS
servo offset directly, and macOS/Windows host behaviour, are noted as **future
refinements** (v1 uses the system-clock-discipline path; the mechanism stays in
the runtime tier, never the spine).

## RR-5 — Trusted-time deferrals (carried from ADR 0002) · accepted

Three items ADR 0002 deferred for v1; confirm before `1.0` whether each stays
deferred or must land:

- **Monotonic epoch marker.** `MonotonicNanos` is boot/process-relative; v1 uses
  it only for intra-chain anomaly detection. The rigorous version makes
  cross-epoch comparison a type error. Confirm v1 can ship with the convention.
- **`SyncSource::Authority` (RFC 3161).** Cryptographic timestamping is a
  different model (proof of a witnessed time anchored to a TSA's own
  traceability, not a local-clock divergence). The enum variant is reserved so
  the type is stable; confirm it is not required for `1.0`.
- **Leap-second representation.** Nanos-since-Unix-epoch inherits Unix
  leap-second smearing; GNSS sources must apply the GPS↔UTC offset upstream.
  Confirm this representational choice is acceptable for the audit use case.

**Owner.** Arjan (AI-assisted). **Touches.** `docs/adr/0002`.

**Resolution (2026-06-09).** Accepted — all three deferrals **stay deferred for
v1**: the monotonic epoch marker (boot/process-relative, used only for
intra-chain anomaly detection), `SyncSource::Authority` (RFC 3161; the variant
stays reserved so the type is stable), and leap-second smearing (nanos-since-
Unix-epoch; GNSS sources apply the GPS↔UTC offset upstream). Each is a future
refinement, not a 1.0 blocker.
