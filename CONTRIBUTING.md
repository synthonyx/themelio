# Contributing to Themelio

Welcome. This is the onboarding package — the goal is that someone (or some
agent) landing here cold can understand *where everything is*, *why it is the
way it is*, and *how to make a change that lands*.
## The 60-second model

Themelio is **compliance-by-construction infrastructure for Rust services**,
built as two tiers under one name:

- **Spine** (`themelio-foundation`) — `#![no_std]` + `alloc`, synchronous,
  dependency-free, `forbid(unsafe_code)`. The shared compliance *vocabulary*;
  the regulatory taxonomy and numeric primitives are default-off features
  (`themelio_foundation::compliance` / `::primitives`). Consumed by everything,
  including the external EOS kernel.
- **Hosted runtime** (`themelio-runtime`, `themelio-storages`, `themelio-apis`,
  and the `themelio` facade) — `std`, async, heavy deps. Where I/O lives. Five
  crates total; see [ADR 0025](docs/adr/0025-consolidate-to-five-crates.md).

Dual-licensed **Apache-2.0 OR MIT**. The full reasoning is in
[`docs/guide/philosophy.md`](docs/guide/philosophy.md).

### The three-layer model

Above the two tiers sits a three-layer usage model
([ADR 0023](docs/adr/0023-boilerplate-layer.md)): **building blocks** (the
Themelio library — universal, unopinionated) → **boilerplates** → **business
logic** (the developer's amended use-case). A *boilerplate* is a worked, copyable
starting point for one standard, built **only from the public API**, that a
developer copies-and-amends rather than depends on. They live in
[`boilerplates/`](boilerplates/) (`publish = false`; the library never references
them) and double as a continuous test that the public API is *sufficient* to
build a credible compliant flow.

## Reading path (in order)

1. [`CLAUDE.md`](CLAUDE.md) — the short, enforceable rulebook (the *law*).
2. [`docs/architecture.md`](docs/architecture.md) — the reference mental model.
3. [`docs/guide/philosophy.md`](docs/guide/philosophy.md) — *why* it is built
   this way; the ideas the rules protect.
4. [`docs/contributing/repo-map.md`](docs/contributing/repo-map.md) — **where
   everything lives.** Start here when you cannot find something.
5. [`docs/contributing/conventions.md`](docs/contributing/conventions.md) — the
   idioms (safe-math, `no_std` spine, type-state, errors, time, hashing) and the
   reason each exists.
6. [`docs/contributing/testing-and-review.md`](docs/contributing/testing-and-review.md)
   — the gates: the compliance matrix, the review dimensions and the preflight
   gate, and CI.
7. [`docs/adr/`](docs/adr/) — the decisions, with an index in
   [`docs/adr/README.md`](docs/adr/README.md).

## Making a change

- **Before non-trivial work**, read `docs/architecture.md`. If scoping a
  milestone, work it into a concrete in-scope plan with an explicit
  Definition of Done (the milestone-kickoff practice) against `docs/roadmap.md`.
- **Adding a primitive, crate, or release?** Follow the matching procedure —
  add-a-primitive, add-a-crate, cutting-a-release. They encode the wiring that
  is easy to get wrong.
- **Review the change along every dimension before it lands**: tier discipline,
  Rust safety (safe-math / unsafe / `no_std` / panics), compliance-matrix sync,
  API stability (semver), and docs. See
  [`docs/contributing/testing-and-review.md`](docs/contributing/testing-and-review.md).
- **Before declaring done**, run the full preflight gate — fmt, clippy, test,
  deny, docs, spine-purity, canary — the same matrix CI runs.
- **Commits**: conventional commits. `Cargo.lock` is committed (reproducible
  CI). The work repo is Gitea (`git.synthonyx.com`); GitHub is a publish mirror.

**Contributing with AI assistance** — if you use an AI coding assistant (Claude
Code, OpenAI Codex, OpenCode, Cursor, …), see
[`docs/contributing/ai-assisted-development.md`](docs/contributing/ai-assisted-development.md)
for the recommended setup + flow and copyable example configs. Those procedures
and review dimensions are tool-neutral; the AI guide shows how to wire them into
whichever assistant you use.

## The three things most likely to trip you up

1. **The spine is sacred.** No `std`, no async, no `unsafe`, no third-party
   deps, no framework-named types. A local pre-edit guard (in the maintainer's
   AI-tool setup) blocks edits that violate this; the `spine-purity` CI job is
   the authoritative backstop. If you are fighting the guard, you are probably
   in the wrong tier.
2. **The compliance matrix is load-bearing**, not documentation. A referenced
   test must exist; a compliance test must be referenced. `cargo test -p
   themelio-compliance-matrix-test` enforces it.
3. **Promote to the spine only at the second consumer** (rule of three). Purity
   is necessary but not sufficient.

If something here is wrong or stale, fixing it *is* a valid contribution.
