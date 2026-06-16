# ADR 0021 — Pause the themelio-lang verification language

- Status: Accepted (carried forward into the rebuild)
- Date: 2026-05 (original); rescoped at the spine/runtime rebuild

> **Numbering note.** This rebuild starts a fresh ADR series — 0001
> (spine/runtime split), 0002 (trusted time), 0003 (hasher-parametric audit
> chain), and onward. This entry keeps its **original number 0020** because the
> decision, the `lang-park` branch, and existing cross-references (CI,
> `release-process.md`) already use it. The gap between the low-numbered rebuild
> ADRs and 0020 is intentional: the intervening numbers were pre-rebuild
> decisions not being re-imported.
>
> **Scope note (this revision).** Earlier wording called the parked work simply
> "the Themelio DSL", which conflated two unrelated things. This ADR pauses
> **only** the verification *language* (`themelio-lang`). It does **not** touch
> the internal macro layer — see "What this does not pause".

## Context

`themelio-lang` was a **separate language** for authoring compliance logic: a
custom surface syntax, a `thm` driver, and an F\*/Z3 formal-verification pipeline
in CI. It is genuinely ambitious — a verified DSL is a large, long-horizon
undertaking — and its payoff is speculative relative to the core library while
its cost is concrete: it widened the maintenance surface and materially slowed
the pipeline.

Realistically, a verification language cannot be justified until the library
itself is well-tested in production. Verifying authored logic against an
unproven foundation optimises the wrong layer; the foundation has to earn trust
in real use first.

## Decision

Development of `themelio-lang` is **paused, not deleted**. Its source is
preserved on the `lang-park` branch (tag `lang-v0.1-park`). The `themelio-lang-*`
crates are excluded from the workspace, and the `themelio-toolchain` /
`themelio-verify` CI jobs are removed from the active pipeline.

The rebuild does not resurrect it. The spine/runtime architecture (ADR 0001) is
the supported way to build compliant services. `themelio-lang` is revisited only
when **both** conditions hold: the library is production-proven, and there is a
concrete, revenue-adjacent reason for a verified language.

## What this does not pause

This pause is about a *separate verified language*. It does **not** cover the
**internal macro layer** (`themelio-macros` / `compose_runtime!`) — the
outer-macro pattern that generates idiomatic wiring over the building blocks in
ordinary Rust. That is a different mechanism (codegen in Rust, no separate
compiler, no proof toolchain), it is a *supported* direction rather than a
parked one, and it has its own decision record. See **ADR 0008 — Idiomatic flows
via an internal macro layer**. Do not read "the DSL is paused" as shelving the
macro layer; the two are unrelated.

## Consequences

- The active pipeline stays fast; no F\*/Z3 toolchain in CI.
- `release-process.md` and `.gitea/workflows/ci.yml` reference this ADR to
  explain the absent `themelio-lang-*` crates and verification jobs.
- Reviving `themelio-lang` is a deliberate future decision requiring its own ADR
  superseding this one, not an incremental un-pause.
- The conflation of "the DSL" is resolved by pairing this ADR (the parked
  language) with ADR 0008 (the supported macro layer).