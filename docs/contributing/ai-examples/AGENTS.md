# AGENTS.md — Themelio

> **Example / template.** This is a tool-neutral instruction file for AI coding
> assistants (OpenAI Codex, OpenCode, Cursor, Gemini CLI, and others that read
> `AGENTS.md`). Copy it to the repository root and amend it to taste. It mirrors
> the enforceable rules in the maintainer's live `CLAUDE.md`; if the two ever
> drift, `CLAUDE.md` and `docs/architecture.md` are authoritative.

The short, enforceable rulebook for work *on* Themelio. `docs/architecture.md`
is the reference; this file is the law. If a task conflicts with this file,
**stop and flag it** rather than working around it.

**Current milestone:** see `docs/roadmap.md`. Scope the next one before coding
(the milestone-kickoff practice); do not build ahead of it silently.

## What Themelio is

Two tiers under one name (read `docs/architecture.md` before non-trivial work):

- **Spine** — `themelio-foundation`, `themelio-compliance`, `themelio-primitives`.
  `#![no_std]` + `alloc`, **synchronous**, dependency-free, `forbid(unsafe_code)`.
  The shared compliance vocabulary, consumed by everything including the external
  Synthonyx EOS kernel.
- **Hosted runtime** — everything else (`-runtime`, `-storage*`, `-audit`,
  `-clock`, `-tracing`, `-password`, `-api-axum`, `-sidecar`, facade). `std`,
  async, tokio. Where I/O and heavy deps live.

Dual-licensed **Apache-2.0 OR MIT**. The permissive license lets the spine be
consumed by the GPL-3.0 EOS, by proprietary/AGPL products, and by third parties
without friction. **Do not add a copyleft dependency.**

## The architectural law (non-negotiable)

1. **The spine never imports the runtime tier.** No `std`, `tokio`, `http`,
   `axum`, `sqlx`, `wasmtime`, or any async runtime in a spine crate. If you
   need one, you are in the wrong tier.
2. **The spine is synchronous.** No `async fn`, no futures, in spine crates.
3. **Adapter idioms never leak into user-facing API.** No `axum`, `hyper`,
   `sqlx`, `tower`, `tonic`, or `hyperlocal` types in any public signature
   outside the adapter crate that owns them. The canary grep must return zero
   hits.
4. **No framework-named types in the spine.** A type called `MifidClock` or
   `GdprRecord` is policy, not a primitive — it belongs in the consuming product.
   The spine holds mechanism-neutral primitives that frameworks *profile over*.
5. **Promote to the spine only at the second real consumer** (rule of three).
   Purity is necessary but not sufficient.

## Rust conventions (enforced by clippy + review)

- **Edition 2024.** `#![no_std]` in every spine crate; `alloc` only.
- **Safe math is mandatory** (`clippy::arithmetic_side_effects = "deny"`). Bare
  `+ - * /` on integers is rejected — use `checked_*` / `saturating_*` /
  `wrapping_*` and domain newtypes that expose only safe arithmetic.
- **`unsafe` is quarantined.** `forbid(unsafe_code)` in spine crates; in the
  runtime tier, `unsafe` only with a `// SAFETY:` comment stating the invariant.
- **`#![deny(missing_docs)]`** on public items in spine crates.
- **Typed errors, no panics in policy paths.** `Result` with typed enums; the
  spine uses `core::error::Error`, never `std::error::Error`.
- **Time only through `T::Clock`** (never `SystemTime::now()` directly; ADR 0002),
  **hashing through the `Hasher` port** (ADR 0003).
- **Type-state where it pays** — a tool, not a religion.

## The compliance matrix is load-bearing

`docs/compliance.md` maps regulation → primitive → layer → test. Every
compliance test must be referenced; every referenced test must exist —
`cargo test -p themelio-compliance-matrix-test` enforces it and must be green
before any commit touching a `compliance_*.rs` / `proptest_*.rs` file or the
matrix. An unconfirmed regulatory mapping is marked `[assumed]` and tracked in
`docs/review-register.md`; the marker drops only when the owner closes the entry.

## Workflow

- Before non-trivial work, read `docs/architecture.md`; scope the milestone
  (milestone-kickoff practice) against `docs/roadmap.md`.
- Apply the **review dimensions** before declaring done: tier discipline,
  Rust safety (unsafe / safe-math / no_std / panics), compliance-matrix sync,
  API-stability (semver of public API), and docs. (Wire these as your tool's
  subagents/roles, or work them as a checklist.)
- Run the **full preflight gate** before declaring any task done — it is the
  same matrix CI runs (commands in `docs/contributing/testing-and-review.md`):
  fmt, clippy (incl. `--all-features`), workspace tests, the compliance-matrix
  test, `cargo deny`, docs, the spine-purity check, and the canary greps.
- A milestone is not done until its docs are updated: the relevant `docs/guide/`
  chapter and the `docs/contributing/` material.
- Conventional commits. `Cargo.lock` is committed (reproducible CI).

## Version + release

- `0.x.y` is pre-production (the public API may break on minor bumps); `1.x.y`
  is the production-ready state. **No pre-release suffixes** — plain `x.y.z`.
- **Before the `1.0` tag, `docs/review-register.md` must be cleared.**
- Releasing is a deliberate human action against a green pipeline (Gitea is the
  work repo; GitHub is a publish-only mirror); crates publish in dependency
  order. It is never automated by an assistant.

## Not in this repo

- The Themelio DSL (`themelio-lang-*`) is paused; do not resurrect it without an
  ADR.
- EOS (`seos-*`) mechanism — object model, capabilities, drivers — is a separate
  project. Themelio shares the *vocabulary* with EOS, never its mechanism.
