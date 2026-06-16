# ADR 0017 — DORA incident reporting: a spine deadline primitive, no dedicated crate

- Status: accepted
- Date: 2026-06-09

## Context

DORA Art. 19 requires a major incident to be reported within a statutory window
(initial notification within 24 hours of awareness). The compliance matrix
carried this as `PLANNED — themelio-incident`. But `themelio-incident` was only
a placeholder name (it appears in no `Cargo.toml`, publish table, or README),
and the kit already has the pieces: `Severity`/`IncidentClass` (spine,
classification — DORA Art. 18 is already live), `RetentionPolicy` (the spine
deadline-policy precedent, ADR 0010), and the audit chain (the evidence sink).

## Decision

- **Add `ReportingDeadline` to `themelio-compliance` (spine)**, mirroring
  `RetentionPolicy` field-for-field: a `Copy` scalar (`window: Duration`) with a
  safe-math predicate `is_overdue(now, detected)`. It is a *mechanism-neutral*
  primitive — a deadline window over `TrustedInstant` — not a framework-named
  type. Which obligation it serves (DORA Art. 19's 24h, NIS2 Art. 23's
  notification windows, …) is the consuming product's profile.
- **No `themelio-incident` crate.** One primitive with one consumer does not earn
  a crate (rule-of-three), and the architecture rule is explicit: build the spine
  as primitives the frameworks profile over, not parallel hierarchies; a
  framework-named type in the spine is the signal you have left "primitive" for
  "policy". ECSPR set the precedent — it needs no crate of its own; DORA Art. 19
  follows it. The matrix placeholder is retired.
- **The `Severity::Critical` "hook" is the existing ordered `Severity`.** The
  spine carries the ordered taxonomy; the product picks the reporting threshold
  (`>= Critical`). Recording the incident reuses the audit chain — an attributable
  `AuditRecord` whose action carries the classification — no new sink.
- **Divergence bound stays off the scalar**, consistent with `RetentionPolicy`:
  a statutory deadline should only be acted on over trusted time, so the product
  checks `now.traceable_within(bound)` before relying on the verdict (the bound
  is product policy, like the threshold).
- Reword matrix row 104 off `themelio-incident` to `ReportingDeadline` + the
  real test. Add to `docs/adr/README.md`. No review-register entry — the DORA
  mapping is confident, not `[assumed]`.

## Consequences

- `themelio-compliance` gains one spine module (`reporting.rs`) and one public
  type (`ReportingDeadline`); no new dependency, no new crate, spine purity
  intact. As a spine type it is consumed by the EOS kernel too, so it carries
  `#[non_exhaustive]` + `Copy` like `RetentionPolicy`.
- A runtime test (`themelio-audit`) proves Art. 19 end to end: a
  `Severity::Critical` incident, the 24h `ReportingDeadline`, and the attributable
  audit-chain evidence. This flips the last PLANNED matrix row — every framework
  row is now live. The remaining M5 work to 1.0 is the adapters and clearing the
  review-register.
