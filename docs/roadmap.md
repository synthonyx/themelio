# Roadmap

Themelio grows by **capability milestone**, not by sequential phase. It is a
library: each milestone makes a real capability work end to end, proves it with
tests + the compliance matrix, records the decisions, and updates the docs.
Milestones are coarse on purpose — they are not a micro-managed phase list, and
reaching each one takes as long as it takes (the `0.x` track exists precisely so
the public API can move while we get there).

Milestone-kickoff — scoping a milestone into a concrete, in-scope plan with an
explicit Definition of Done — is the practice; do not build ahead of the current
milestone silently.

**Current milestone:** M5 (also tracked in `CLAUDE.md`).

## Definition of Done — applies to every milestone

A milestone is done when **all** of these are green:

- The capability runs end to end — a concrete demo (a `cargo test`, an example,
  or a console session) that proves it, named in the milestone's kickoff.
- The full preflight gate passes: fmt, clippy (incl. `--all-features`), docs,
  msrv, deny, the workspace tests, the spine-purity gate, and the canary greps.
- The compliance matrix (`docs/compliance.md`) reflects the capability — new
  rows live (not `PLANNED`) with their tests existing and referenced; any
  unconfirmed mapping marked `[assumed]` with a `docs/review-register.md` entry.
- Every non-trivial design decision has an ADR in `docs/adr/`.
- The docs are updated (`docs-scribe`): the relevant developer-guide chapter and
  the contributor docs (`docs/contributing/`) reflect what changed.

## Milestones

### M0 — Spine scaffold *(done)*
**Goal.** The workspace compiles, CI is green, and the architectural law is
enforced by a local pre-edit guard and the `spine-purity` CI job.
**DoD.** `cargo build --workspace` clean; the full preflight gate green on the
empty spine; the law demonstrably blocks a `std`/async edit to a spine crate.

### M1 — Trusted-time + audit-chain vertical *(done)*
**Goal.** The first real primitives, end to end: `Clock` / `TrustedInstant` /
`Traceability` in the spine (ADR 0002), the `Hasher`-parametric audit chain
(ADR 0003), `TrustedInstant` embedded in `AuditEntry`, and a hosted
`SystemClock` deriving its bound from `adjtimex` (RR-4).
**DoD.** Time + audit-chain compliance tests green; the MiFID RTS 25 divergence
predicate runs over a real chain; matrix rows live; guide chapter + repo-map
updated. This is the slice that exercises the matrix, the local pre-edit guard,
and the review dimensions together — build it first.

### M2 — Compass thin vertical *(done)*
**Goal.** One real GRC slice built against the spine — evidence ingested, mapped
to a control, a divergence/erasure predicate asserted. Proves the spine
abstraction with a revenue product before any of it is declared stable (the
"library first, but shaped by a real consumer" rule).
**DoD.** A runnable Compass slice; the spine survived contact with a product
without growing a product-shaped type; any generalisation went through the
rule-of-three.

### M3 — Runtime-tier foundations *(done)*
**Goal.** The hosted runtime: the `Config` seam, `Dispatch`/`DispatchAsync`,
the storage `Backend` trait + in-memory backend, `RuntimeBuilder`.
**DoD.** A minimal service composes RTMs and runs; layering + api-stability
reviewers clean; adapter idioms do not leak (canary green).

### M4 — Framework coverage build-out *(done)*
**Goal.** Implement the eight v1 frameworks gradually as primitives-that-profile
(GDPR, NIS2, DORA, eIDAS 2.0, PSD2 SCA, ISO/IEC 27001, MiFID II, ECSPR) — never
parallel hierarchies.
**DoD.** Per-framework matrix coverage with tests; no framework-named type in
the spine; `[assumed]` mappings resolved as each framework lands.

### M5 — Production hardening → `1.0` *(current)*
**Goal.** Encryption-at-rest, the Postgres backend, the HTTP/sidecar adapters,
incident reporting — the multi-dimensional production-ready state.
**DoD.** The `1.0` criteria in `docs/release-process.md`; **`docs/review-register.md`
fully cleared**; real customer use.
**Status.** Postgres backend (M5.1), backend subject-erasure + encryption-at-rest
(M5.2), and DORA Art. 19 major-incident reporting (M5.3, the last PLANNED matrix
row — by spine reuse, no incident crate; ADR 0017) are done. With M5.3 **every
one of the eight frameworks has live matrix coverage — 0 PLANNED.** The
HTTP adapter behind `themelio-apis`' `axum` feature (M5.4, ADR 0018) is done, and the
**review-register is cleared** (M5.6 — RR-1..5 accepted 2026-06-09, the MiFID/ECSPR
`[assumed]` markers dropped). The remaining path to `1.0` is the `sidecar`
adapter and the general `1.0` criteria.

> Milestones are sequenced by dependency, not locked: M1 and the start of M3 can
> overlap once the spine primitives M2 needs exist. Re-sequencing is a roadmap
> change — make it explicitly here, not silently in a kickoff.
