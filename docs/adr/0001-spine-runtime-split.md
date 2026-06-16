# ADR 0001 — Spine / runtime split

- Status: accepted
- Date: 2026-06-08
- Supersedes: the previous single-tier "kernel + infrastructure" framing

## Context

Themelio began as a single-tier Rust library: `themelio-foundation` ("the
kernel") plus infrastructure crates, all assuming `std` and async (AFIT in
`Dispatch`/`Hooks`). Three consumers now pull on it: hosted web services and
the Synthonyx Sovereign app suite, Synthonyx Linux tooling, and — critically —
the Synthonyx EOS kernel, a `no_std` RISC-V operating system that independently
re-derived the same compliance core (origin, classification, audit chain,
trusted time). Keeping the compliance vocabulary entangled with `std` and async
means EOS cannot reuse it, so the core would be maintained twice.

## Decision

Split Themelio into two tiers that share one name:

- **Spine** — `themelio-foundation`, `themelio-compliance`, `themelio-primitives`.
  `#![no_std]` + `alloc`, **synchronous**, dependency-free, `forbid(unsafe_code)`,
  strictest lints (safe-math `deny`, `missing_docs`). The shared compliance
  vocabulary and port-trait *definitions*. Consumed by everything, including
  external `no_std` consumers like EOS.
- **Hosted runtime** — every other crate. `std`, async, tokio/axum/sqlx/
  wasmtime. Where I/O and heavy dependencies live. The async `Dispatch`/
  `DispatchAsync`/`Backend` traits move here, out of the spine.

Dependencies point inward only (runtime → spine). The spine never imports the
runtime tier, `std`, or an async runtime. Adapter idioms never appear in
user-facing API. EOS depends on the spine only and provides its own port impls;
EOS *mechanism* never moves into Themelio.

## Consequences

- EOS and hosted services share the *vocabulary* (types, trait shapes) without
  sharing the *runtime*. The async dispatch model stays hosted-only; a kernel
  schedules its own work.
- The spine becomes a small, semver-sensitive contract held to the union of
  both projects' strictest conventions, because EOS tracks it.
- Some primitives flow EOS → spine (trusted time, hasher-as-a-port, safe-math
  newtypes); see ADR 0002, ADR 0003.
- "Is this pure?" is necessary but not sufficient for spine membership; a
  rule-of-three second-consumer test applies, to avoid a god-library.
