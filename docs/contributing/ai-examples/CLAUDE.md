<!--
  Example / snapshot. This reproduces the maintainer's live repo-root CLAUDE.md
  as an adaptable template for Claude Code users. The authoritative version is
  the one at the repository root; adapt the project-specifics to your own.
  Codex/OpenCode/Cursor/Gemini users want the tool-neutral `AGENTS.md` instead.
-->

# CLAUDE.md — Themelio

The short, enforceable rulebook. `docs/architecture.md` is the reference;
this file is the law. If a task conflicts with this file, stop and flag it.

**Current milestone:** see `docs/roadmap.md`. Open the next one with the
`milestone-kickoff` skill; do not build ahead of it silently.

## What Themelio is

Two tiers under one name (read `docs/architecture.md` before non-trivial work):

- **Spine** — `themelio-foundation`, `themelio-compliance`, `themelio-primitives`.
  `#![no_std]` + `alloc`, **synchronous**, dependency-free, `forbid(unsafe_code)`.
  The shared compliance vocabulary. Consumed by everything, including the
  external Synthonyx EOS kernel.
- **Hosted runtime** — everything else (`-runtime`, `-storage*`, `-audit`,
  `-clock`, `-tracing`, `-password`, `-api-axum`, `-sidecar`, facade). `std`,
  async, tokio. Where I/O and heavy deps live.

Dual-licensed **Apache-2.0 OR MIT**. The permissive license is deliberate: it
lets the spine be consumed by the GPL-3.0 EOS, by proprietary/AGPL products,
and by third parties without friction. Do not add a copyleft dependency.

## The architectural law (non-negotiable)

1. **The spine never imports the runtime tier.** It never imports `std`,
   `tokio`, `http`, `axum`, `sqlx`, `wasmtime`, or any async runtime.
2. **The spine is synchronous.** No `async fn`, no futures, in spine crates.
3. **Adapter idioms never leak into user-facing API.** No `axum`, `hyper`,
   `sqlx`, `tower`, `tonic`, or `hyperlocal` types in any public signature
   outside the adapter crate that owns them. The canary grep must return zero
   hits.
4. **No framework-named types in the spine.** A type called `MifidClock` or
   `GdprRecord` is policy, not a primitive — the spine holds mechanism-neutral
   primitives that frameworks *profile over*.
5. **Promote to the spine only at the second real consumer** (rule of three).

## Rust conventions (enforced by clippy + reviewers)

- **Edition 2024.** `#![no_std]` in every spine crate; `alloc` only.
- **Safe math is mandatory** (`clippy::arithmetic_side_effects = "deny"`).
- **`unsafe` is quarantined** (`forbid(unsafe_code)` in the spine; elsewhere only
  with a `// SAFETY:` comment).
- **`#![deny(missing_docs)]`** on public spine items.
- **Typed errors, no panics in policy paths**; the spine uses
  `core::error::Error`, never `std::error::Error`.
- **Time only through `T::Clock`** (ADR 0002); **hashing through the `Hasher`
  port** (ADR 0003).
- **Type-state where it pays** — a tool, not a religion.

## The compliance matrix is load-bearing

`docs/compliance.md` maps regulation → primitive → layer → test. Every
compliance test must be referenced; every referenced test must exist
(`cargo test -p themelio-compliance-matrix-test`). Use the `compliance-mapper`
agent when adding primitives. Unconfirmed mappings are `[assumed]` and tracked in
`docs/review-register.md`.

## Workflow

- Before non-trivial work: read `docs/architecture.md`; read the relevant skill
  in `.claude/skills/`; scope a milestone with `milestone-kickoff`.
- Use the agents: `layering-reviewer`, `rust-safety-reviewer`,
  `compliance-mapper`, `api-stability-reviewer`, `docs-scribe`.
- A milestone is not done until its docs are updated (`docs-scribe`).
- Before declaring any task done, run `/preflight`.
- Conventional commits. `Cargo.lock` is committed.

## Version + release

- `0.x.y` is pre-production; `1.x.y` is production-ready. **No pre-release
  suffixes** — plain `x.y.z`.
- **Before the `1.0` tag, `docs/review-register.md` must be cleared.**
- Releasing is the `cutting-a-release` skill; tagging/publishing are human
  actions against a green pipeline.

## Things that are NOT in this repo

- The Themelio DSL (`themelio-lang-*`) is paused; do not resurrect it without an
  ADR.
- EOS (`seos-*`) mechanism is a separate project. Themelio shares the
  *vocabulary* with EOS, never its mechanism.
