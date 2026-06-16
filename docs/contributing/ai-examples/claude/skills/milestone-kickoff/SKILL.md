---
name: milestone-kickoff
description: Use at the start of a Themelio roadmap milestone to turn the milestone's entry in docs/roadmap.md into a concrete, in-scope plan with an explicit Definition of Done, correct tier/crate placement, and the test/review/docs gates. Use when advancing from one milestone to the next, re-opening a milestone, or when a chunk of work is large enough to need scoping before coding. Themelio grows by capability milestone, not by phase; this keeps a Claude-Code-built library from sprawling.
---

# Opening a Themelio milestone

Keeps a library that an agent is building from sprawling. One milestone at a
time; each ends in a runnable capability plus its docs (developer-guide chapter
+ contributor docs) and a green matrix. This is the Themelio analogue of EOS's
phase-kickoff, adapted to a library: the unit is a **capability milestone**, the
placement question is **which tier/crate**, and the docs that close a milestone
are the **guide** and the **contributor onboarding**, not a sysadmin manual.

## 1. Confirm the gate

- The previous milestone's **DoD in `docs/roadmap.md` must be green** — its demo
  passes, `/preflight` is green (fmt, clippy incl. `--all-features`, docs, msrv,
  deny, tests, **spine-purity**, **canary**), the matrix reflects it, its ADRs
  exist, and its docs are written. If not, finish that first.
- Update the **Current milestone** line in `docs/roadmap.md` and `CLAUDE.md`.

## 2. Read the contract

- Read the milestone entry in `docs/roadmap.md` and the docs it references
  (`architecture.md`, the relevant ADRs, `compliance.md`). Restate the
  milestone's Goal and DoD in your own words so scope is unambiguous.

## 3. Plan in-scope only

- Break the milestone into small, reviewable, individually-testable steps. For
  each, decide the **tier and crate** it belongs in (`docs/architecture.md`):
  push compliance vocabulary into the **spine**; keep I/O, async, and heavy deps
  in the **runtime tier**; never add a framework-named type to the spine.
- Apply the **rule of three**: a new primitive earns a spine home only at the
  *second* real consumer. First consumer → build it in place.
- Identify which steps are **host-testable** (most spine logic) versus needing a
  real backend/adapter/sidecar. Do the spine logic first — it is faster and
  proves the compliance concept before I/O gets in the way.
- Note where **safe-math newtypes** and **type-state** apply, and which
  guarantees deserve a `trybuild` compile-fail test.
- List the audit / classification / trusted-time / erasure obligations the
  milestone introduces, so they are built in, not retrofitted.

## 4. Record decisions

- For any non-trivial design choice, write an ADR in `docs/adr/` **before
  coding**, and add it to `docs/adr/README.md`. If the choice rests on an
  unconfirmed assumption (a regulatory mapping, a tuning constant), add a
  `docs/review-register.md` entry and mark the matrix row `[assumed]`.

## 5. Set the exit criteria explicitly

Write them down at kickoff; they are the milestone's contract:

- The concrete **demo** that proves the DoD (the exact `cargo test`, example, or
  session to run).
- Reviews required to land: `layering-reviewer` PASS and `rust-safety-reviewer`
  PASS always; `compliance-mapper` PASS for anything touching audit / trusted
  time / classification / erasure / a matrix row; `api-stability-reviewer` PASS
  for any public-API change.
- The compliance matrix updated — rows live (not `PLANNED`), tests existing and
  referenced, `themelio-compliance-matrix-test` green.
- The **docs updated** (`docs-scribe`): the relevant `docs/guide/` chapter
  written/updated, and the `docs/contributing/` material (repo-map, conventions,
  testing-and-review) updated to reflect new crates, primitives, or gates.

## 6. Guard the boundary

- If a step needs out-of-milestone work, **stop**: carve a minimal in-milestone
  slice or propose an explicit `docs/roadmap.md` change. Do not build ahead
  silently.
- Decided and not to be reopened without an ADR: the spine/runtime split
  (ADR 0001), trusted time in the spine (ADR 0002), the hasher-parametric chain
  (ADR 0003), the Apache-2.0 OR MIT license, and the paused DSL (ADR 0021).
  Leave genuinely open items open (the `[assumed]` regulatory mappings and the
  RR-* register entries) unless the human has decided them.
