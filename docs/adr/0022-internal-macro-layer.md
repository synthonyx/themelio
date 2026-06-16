# ADR 0022 — Idiomatic flows via an internal macro layer (themelio-macros)

- Status: Accepted (direction); implementation deferred (see "When to build it")
- Date: 2026-06-09

> **Numbering.** Next free number — likely 0008 if the decimal primitive took
> 0007. Confirm against your tree and add to `docs/adr/README.md`.
>
> **Wording constraint.** The conceptual lineage of this pattern is a well-known
> Rust runtime framework's macro system. Its ecosystem names are **banned by the
> CI canary** (the clean-room ecosystem grep scans `docs/adr/`), so this ADR — and
> any code comment or doc that follows — describes the pattern generically and
> never names that ecosystem. Use the Themelio-native names (`compose_runtime!`,
> `themelio-macros`) only.

## Context

Building a service on the spine + runtime means writing repetitive, error-prone
wiring by hand: implementing each module's `Config` associated types, its
dispatch entry points, an optional call enum, and composing registered modules
into a runtime. Done by hand at scale, this is boilerplate where mistakes are
easy and easy to miss.

There are two ways to make authoring ergonomic:

- A **separate language** with its own compiler and verifier — `themelio-lang`.
  That is parked (ADR 0021): too ambitious, and not justifiable until the
  library is production-proven.
- An **internal macro layer**: generate the wiring from terse Rust declarations
  using the *outer-macro pattern* — an attribute macro on each module plus an
  aggregating macro that wires the registered modules into a runtime. This stays
  entirely in Rust, needs no separate compiler or proof toolchain, and keeps the
  library as the building blocks while the macros supply the idiomatic flows.

The second is the realistic, near-term path. It is also already anticipated in
the architecture: `compose_runtime!` is referenced as the eventual runtime
composer, hand-written today and macro-generated later.

The boilerplate layer (ADR 0023) is the source of the hand-written flows this
macro layer will eventually distil. The macro extracts the wiring repetition
that appears across boilerplates and real applications.

## Decision

The idiomatic-flows layer is an **internal macro layer**, provided by a
proc-macro crate `themelio-macros` (name provisional):

- An **attribute macro** to declare a module/RTM, generating its `Config`
  plumbing, its call enum, and its dispatch glue from a terse declaration.
- The **`compose_runtime!`** aggregating macro, wiring registered modules into a
  runtime that implements every module's `Config` trait.

The division of labour is firm: the **library is the building blocks**
(hand-written spine and runtime traits and types); the **macros are idiomatic
flows over them**. The macros add no capability that is not expressible by hand.

## Design constraints

These are the load-bearing parts — get them wrong and the macro layer erodes the
guarantees the rest of the project protects.

- **Targets the runtime tier.** What the macros generate is dispatch, `Config`
  wiring, and runtime composition — all hosted concerns. The macro layer is a
  hosted-tier feature, like the async dispatch model, and does not generalise to
  the kernel.
- **The spine stays hand-written and proc-macro-free.** `themelio-macros`
  depends on the usual proc-macro build tooling, so it is **not** a spine crate
  and **no spine crate depends on it**. The spine keeps its zero-dependency
  guarantee and its `no_std` consumability intact. Spine crates are small and
  stable; they do not need codegen.
- **EOS does not use it.** Like `Dispatch`, the macro layer is hosted-only. The
  EOS kernel re-derives its own composition over the spine vocabulary and never
  depends on `themelio-macros`.
- **No magic; the macro is sugar over a public API.** A user must always be able
  to hand-write exactly what the macro generates, and the generated code must be
  inspectable (`cargo expand`). This preserves the auditability the project
  depends on — there is no privileged path the macro can take that hand-written
  code cannot. It also keeps the macro honest: if it can generate it, you could
  have written it.
- **Macro-generated public API is public API.** The API-stability review treats
  what `compose_runtime!` and the attribute macro expose with the same semver
  scrutiny as hand-written public items.

## When to build it

Deferred. The trigger is observable: when the same wiring boilerplate appears
across several boilerplates/applications, that repetition is the macro's spec.
Until then the boilerplates are the ergonomics story, and the library is used
as-is. Build applications first; extract the macro from proven repetition, not
from a guess.

## Consequences

- A new runtime-tier proc-macro crate `themelio-macros`, added via the
  add-a-crate procedure when the time comes; the spine does not depend on it.
- `compose_runtime!` and the module attribute macro become the public ergonomic
  surface; their generated API is held stable like any other.
- This is distinct from `themelio-lang` (ADR 0020): no separate language, no
  formal-verification toolchain. The two together resolve the earlier conflation
  of "the DSL".
- It complements ADR 0001: ADR 0001 defines the building blocks; this defines how
  idiomatic flows sit on top of them.
- Roadmap: this is the `compose_runtime!` item; sequence it after enough
  hand-written wiring exists to justify codegen.
- Wording: keep the banned ecosystem names out of every committed file
  (ADRs, comments, docs) — the canary enforces it.