# ADR 0008 — PII classification, the optional-serde stance, and the erasure model

- Status: accepted
- Date: 2026-06-08

## Context

GDPR (and ISO 27001) need personal data to carry its *category* through the
type system so it can be redacted in logs, routed for erasure, and handled per
its sensitivity. The compliance flow (architecture.md) specifies `Pii<T, C>`
with a category-showing-but-value-redacting `Debug`, a *transparent* serde
round-trip, and routing on `C::CATEGORY`; and `Secret<T>` with serialization
**not implemented**. Two design questions fall out: where the category markers
live (the spine must stay free of framework-named types), and how the spine
expresses serde behaviour while being dependency-free.

## Decision

**`Pii<T, C: PiiCategory>` and the `PiiCategory` trait live in
`themelio-foundation`; the GDPR category *markers* live in
`themelio-compliance`.** `PiiCategory` is mechanism-neutral
(`const CATEGORY: &'static str`), so it belongs in the spine's foundation. The
concrete categories — `Personal`, `Pseudonymous`, `Sensitive` — are GDPR
taxonomy, so they are zero-sized markers in `themelio-compliance` (the one crate
permitted regulation-flavoured names). Foundation thus gains no framework name;
a value is typed `Pii<String, themelio_compliance::Sensitive>`.

`Pii<T, C>`'s `Debug` prints `Pii<CATEGORY>(<redacted>)` (never the value).

**Serde is an optional, default-off feature on the spine crates.** With
`--features serde`, `Pii<T, C>` gets a *transparent* `Serialize`/`Deserialize`
that delegates to `T` (the category rides in the type, not the bytes), and
`Secret<T>` gets **no** serde impl at all (a `trybuild` compile-fail test proves
`Secret` is not `Serialize`). With the feature off — the default, and what the
EOS kernel build uses (`default-features = false`) — the spine pulls nothing and
stays `no_std` + dependency-free. **"Dependency-free" is therefore a property of
the default/kernel build; an optional, off-by-default integration feature does
not violate it** (the `spine-purity` gate checks `--no-default-features`, and its
denylist is for runtime-only crates, not serde).

**Erasure is split spine/runtime.** The spine defines `DataSubjectId` (an opaque
subject identifier, in `themelio-compliance`) and `Erasable` — a trait a value
implements to say *which* subject it belongs to and to scrub itself:

```rust
pub trait Erasable {
    fn subject_id(&self) -> &DataSubjectId;
    fn erase(&mut self);
}
```

The GDPR Art. 17 **fan-out** — indexing by `subject_id` and cascading the
erasure across a real backend — is runtime-tier and **deferred** to a later M4
increment (it needs the storage backend's index). This increment defines the
spine trait surface only.

## Consequences

- Foundation stays framework-name-free; `themelio-compliance` carries the GDPR
  categories and `DataSubjectId`/`Erasable`, consistent with its charter.
- The spine's default build remains dependency-free + `no_std`; serde is opt-in
  for hosted consumers. CLAUDE.md / architecture's "dependency-free" wording is
  clarified to mean the default build (optional default-off features permitted).
- `Secret` *cannot* be serialised (enforced + trybuild-tested); `Pii`
  round-trips transparently under the feature — matching the architecture spec.
- The erasure mechanism (spine trait) is set; the backend fan-out lands with the
  storage-erasure increment, so the matrix's storage-erasure rows stay `PLANNED`
  for now while the `Erasable` *trait-surface* row goes live.
