# Boilerplates

Worked, **copyable** starting points for building a compliant flow for a specific
standard on top of Themelio. Governed by [ADR 0023](../docs/adr/0023-boilerplate-layer.md).

> **Empty for now, by design.** This directory holds the structure and
> conventions; no boilerplate exists yet. The first one is written **with the
> first real application, not before** (likely an ECSPR onboarding flow, given
> Compass) — a boilerplate extracted from an app you are building reflects genuine
> use, where a speculative one would not.

## The three-layer model

1. **Building blocks** — the Themelio library (spine + runtime). Universal,
   unopinionated, no regulator baked in: an auth gate, an attributable record, a
   time-bounded deadline, classification.
2. **Boilerplates** — *this directory*. Worked, copyable implementations for a
   specific standard, opinionated where the library refuses to be. Because it is
   the developer's copy, an opinion they disagree with costs an edit, not a
   workaround.
3. **Business logic** — the developer's amended use-case, in their own repo.

A boilerplate does double duty: it shows how the library is meant to be used, and
it is a continuous test that the **public API is sufficient** to build a credible
compliant flow.

## The five rules (ADR 0023)

1. **Built only from the public API.** A boilerplate uses nothing a developer
   could not use by hand — the `themelio` facade (or the published crates), never
   a private path into the library's internals. If a boilerplate needs something
   the public API lacks, that is a **missing building block — fix the library**,
   not a reason to reach inside. This is exactly what makes boilerplates the best
   available test of API sufficiency.
2. **The library never depends on or references a boilerplate.** Dependencies are
   **one-way, boilerplate → library**. Enforced by the `layering-reviewer` review
   and a CI canary grep (`grep -RnE 'boilerplates/' crates/` must be empty).
3. **Copyable, not dependable.** A boilerplate is forked into a consumer's repo
   and owned by them; nothing depends on it as a library. Every member crate sets
   **`publish = false`**, which enforces "never a crates.io dependency."
4. **Copy-ready as shown.** A boilerplate's `Cargo.toml` shows the dependency line
   a real consumer writes — see *The dev-dependency pattern* below.
5. **Versioned as starting points with a shelf life.** A boilerplate encodes a
   regulator's parameterisation *as of a date*; regulations move. Each carries a
   `current as of <date> / verify against the live regulation` note, and
   high-value ones get an owner who refreshes them (the same posture as
   `docs/review-register.md`).

## The dev-dependency pattern

A boilerplate's `Cargo.toml` shows the **real registry line a consumer copies**:

```toml
[package]
name = "ecspr-onboarding"   # example; the first real boilerplate names itself
publish = false             # copyable, not dependable

[dependencies]
themelio = "0.6"            # the line a developer who forks this would write
```

During development, a workspace-root `[patch.crates-io]` redirects that registry
dependency to the local facade, so **CI builds the boilerplate against the current
in-tree code** while the artifact a user copies stays the real registry line:

```toml
# in the workspace-root Cargo.toml
[patch.crates-io]
themelio = { path = "crates/themelio" }
# …plus any other published member the boilerplate depends on, each mapped to
# its local path.
```

This block lives **commented-ready** in the root `Cargo.toml` today (an unused
patch warns on every build). The first boilerplate uncomments it and pins
`themelio` to the **then-current** version — the facade is `0.6.0` (ADR 0024),
so `themelio = "0.6"` as shown above is the real line a developer copies.

## Placement and publishing

- Boilerplate crates are **workspace members** under `boilerplates/*` (a glob
  member group in the root `Cargo.toml`), each **`publish = false`**, **leaf-only**.
- They are **not** `themelio-*` library crates and never become part of the
  published library surface.
- They **do** go to the public **GitHub mirror** (they are demonstrations, not
  secrets) but **never to crates.io** (`publish = false`).
- They add **no compliance-matrix row** — a boilerplate *consumes* the matrix's
  primitives, it does not extend it.
- They are the design input and trigger for the internal macro layer
  ([ADR 0022](../docs/adr/0022-internal-macro-layer.md)): the wiring repetition
  that appears across several boilerplates is that macro's eventual spec.
