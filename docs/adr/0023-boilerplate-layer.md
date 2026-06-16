# ADR 0023 — The boilerplate layer

- Status: Accepted
- Date: 2026-06-12

> **Numbering.** Assumes the internal macro layer is 0022 in your tree; this is
> the next free number. Confirm and add to `docs/adr/README.md`.

## Context

Closing RR-3 established the edge between Themelio and its consumers: the library
provides **building blocks** — mechanism and evidence (an auth gate, an
attributable record, a time-bounded deadline, classification) — while the
**regulator-specific parameters** (what the knowledge test asks, what passes, how
long a reflection period runs) are business logic the consumer owns, because they
vary by regulator, jurisdiction, and time.

Trying to push those parameters *into* the library is the failure mode: the
closer a primitive gets to discharging a specific article, the more it bakes in
one regulator's assumptions and the more it becomes a burden for every use-case
that does not match them.

There is a productive middle layer. A **boilerplate** is a worked implementation
for a specific standard — built from the library's primitives — that a developer
**copies and amends** rather than depends on. It is opinionated where the library
refuses to be, but because it is the developer's copy, an opinion they disagree
with costs an edit, not a workaround. Boilerplates do double duty: they
demonstrate how the library is intended to be used, and they are a continuous
test that the public API is *sufficient* to build a credible compliant flow.

## Decision

Adopt a three-layer model and give the middle layer a home:

1. **Building blocks** — the Themelio library (spine + runtime). Universal,
   unopinionated, no regulator baked in.
2. **Boilerplates** — worked, copyable starting points for specific standards.
3. **Business logic** — the developer's amended use-case.

Boilerplates live in the **same monorepo** as the library, as their own
workspace member crates under a top-level directory (e.g. `boilerplates/`), each
`publish = false`. The decision rests on five rules:

- **Built only from the public API.** A boilerplate uses nothing a developer
  could not use by hand. If one needs something the public API lacks, that is a
  missing *building block* — fix the library — not a reason to reach inside.
  This is what makes boilerplates the best available test of API sufficiency.
- **The library never depends on or references a boilerplate.** Dependencies
  point boilerplate → library, one way, enforced by `layering-reviewer`.
- **Copyable, not dependable.** A boilerplate is forked into a consumer's repo
  and owned by them; nothing depends on it as a library. `publish = false`
  enforces "never a crates.io dependency."
- **Copy-ready as shown.** A boilerplate's `Cargo.toml` shows the dependency line
  a real consumer writes (`themelio = "0.6"`), with a workspace
  `[patch.crates-io]` pointing to the local path during development — so CI
  tests against current code while the artifact a user copies is the real thing.
- **Versioned as starting points with a shelf life.** A boilerplate encodes a
  regulator's parameterisation *as of a date*; regulations move. Each carries a
  "current as of … / verify against the live regulation" note, and high-value
  ones get an owner who refreshes them — the same posture as the review register.

Standard-specific boilerplates are product-layer in spirit (Compass-adjacent),
but are colocated in the monorepo for the testing property above. They are **not**
`themelio-*` library crates and never become part of the published library
surface.

## Consequences

- The monorepo gains a `boilerplates/` member group: `publish = false`, leaf
  only, public-API only, library-never-references-them.
- Boilerplates **do** go to the public GitHub mirror (they are demonstrations,
  not secrets) but **not** to crates.io (`publish = false`).
- They are the continuous proof that the primitives suffice; a boilerplate that
  cannot be built from the public API is a library gap surfaced early, while it
  is cheap to fix.
- They become the design input and the trigger for the internal macro layer
  (ADR 0022): the wiring repetition that appears across several boilerplates is
  the macro's eventual spec. Until that repetition is real, the boilerplates are
  the ergonomics story and the macro stays deferred.
- Each boilerplate is a candidate `review-register` line for regulatory currency.
- No new library primitive and no compliance-matrix row — boilerplates consume
  the matrix's primitives, they do not extend it.

## When to write the first one

With the first real application, not before. A boilerplate extracted from a real
app you are building (rather than written speculatively) is the one that reflects
genuine use. Set up the structure and conventions now; add the first boilerplate
(likely an ECSPR onboarding flow, given Compass) when the first app needs it.