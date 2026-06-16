# Conventions and idioms — and why each exists

`CLAUDE.md` states the rules tersely because it is the law. This explains the
*reasoning*, so you can apply them in cases the rules do not spell out. When the
law and this doc seem to conflict, the law wins and this doc is the bug.

## The spine is `no_std`, synchronous, dependency-free, `unsafe`-free

**Why.** The spine is consumed by both a hosted web service and an external OS
kernel (EOS) that runs under QEMU with `no_std`. Anything the spine imports, the
kernel must tolerate. `std` and async runtimes are not available there;
third-party deps widen the trust and audit surface of a compliance core; and a
compliance vocabulary that needs `unsafe` to express itself is suspect. Keeping
the spine to `core` + `alloc`, synchronous, and `forbid(unsafe_code)` is what
lets one vocabulary serve both ends honestly. The `spine-guard` hook enforces it
locally; the `spine-purity` CI job is the backstop.

**In practice.** Need `std`, async, `tokio`, or a third-party crate? You are in
the runtime tier, and that is fine — put it there. Errors in the spine use
`core::error::Error`, never `std::error::Error`.

"Dependency-free" means the **default (and kernel) build**: an optional,
default-off integration feature is permitted — e.g. the spine's `serde` feature,
which the `default-features = false` kernel build never pulls (ADR 0008). The
`spine-purity` gate checks the `--no-default-features` build, so this stays
honest.

## Safe math is mandatory

**Why.** `clippy::arithmetic_side_effects = "deny"` rejects bare `+ - * /` on
integers. Silent overflow in a compliance primitive — a retention window, a
divergence bound, a chain index — is a correctness and audit failure, not a
rounding quirk. Forcing the choice (`checked_*` / `saturating_*` / `wrapping_*`)
makes the overflow behaviour a decision on the record.

**In practice.** Wrap domain quantities in newtypes that expose only safe
arithmetic — no bare `impl Add`. `WallClock(i128)` (ADR 0002) is the strictest
form: it implements *no* `core::ops` arithmetic at all, only `from_nanos` /
`as_nanos` accessors, so a timestamp simply cannot be added to. Where a newtype
*does* need arithmetic, it exposes a checked method — `MonotonicNanos` offers
`checked_duration_since` (checked subtraction returning `Option`), never a bare
operator.

## Time is a `TrustedInstant`, never a bare timestamp

**Why.** A bare timestamp says nothing about how much to trust it; regulators
(MiFID II RTS 25) and self-reporting services both care about *divergence from
UTC*. Every audit-relevant event carries a `TrustedInstant` whose `Traceability`
records that bound, so a compliance check becomes a predicate over recorded
evidence. See ADR 0002 for the derivation of the bound; never call
`std::time::SystemTime::now()` directly (the `disallowed-methods` lint blocks
it) — time comes through `T::Clock`.

## Hashing goes through the `Hasher` port

**Why.** The audit chain's integrity logic must be identical whether it runs
under BLAKE3 (hosted default) or SHA-256 (EOS, constrained targets). Hardcoding
a primitive would fork the logic. Parameterise over a `Hasher` port (ADR 0003);
record the algorithm in the chain header so a cross-consumer verifier never
assumes.

## No framework-named types in the spine

**Why.** A `MifidClock` or `GdprRecord` is *policy*, and policy belongs in the
consuming product, not the shared vocabulary. The spine holds mechanism-neutral
primitives that the eight frameworks *profile over* — one audit chain + trusted
time serves MiFID record-keeping and DORA incident evidence alike. Framework
names live in `docs/compliance.md`, not in type names. (The foundation's
`compliance` feature module is the one exception, and only for taxonomy *data*
like `Nis2Class`.)

Regulation names are, of course, fine in rustdoc *prose* — that is where you
explain what a primitive profiles over. The workspace `clippy.toml` lists the
mixed-case ones (`MiFID`, `eIDAS`) under `doc-valid-idents` so
`clippy::doc_markdown` does not demand backticks that would wrongly render a
regulation name as a code span; add a name there only if the lint actually flags
it (all-caps or caps+digit names like GDPR, NIS2, DORA are not flagged).

## Promote to the spine only at the second consumer (rule of three)

**Why.** Purity is necessary but not sufficient. A clean, reusable type with a
single consumer is still speculative generality — it stays with that consumer
until a second one independently needs it. This is how trusted time, the
hasher-port, and the safe-math discipline reached the spine *from* EOS, rather
than being guessed at up front.

## `unsafe` is quarantined; type-state where it pays

**Why.** In the runtime tier, `unsafe` is allowed only with a `// SAFETY:`
comment stating the invariant, and is confined to adapter crates that own a
boundary. Type-state (encoding a lifecycle or verification order in the type
system so a misuse fails to compile) is a tool, not a religion — use it where a
wrong order would be a real hazard, and a plain enum or `Result` where that is
clearer. A guarantee worth a compile error gets a `trybuild` compile-fail test.

## Typed errors, no panics in policy paths

**Why.** A compliance path that can panic can take down an audit write. Use
`Result` with typed enums that compose into `DispatchError` via `Into`. Reserve
panics for genuine invariant violations, not control flow.
