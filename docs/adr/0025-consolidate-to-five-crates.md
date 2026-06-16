# ADR 0025 — Consolidate to five crates; heavy deps as features

- Status: Accepted
- Date: 2026-06-16

## Context

The rebuild grew to 14 published crates (3 spine + 10 runtime-tier + facade).
That granularity bought little: every crate is versioned in **lockstep** (one
workspace version, internal pins bumped together), so the main benefit of
separate crates — independent semver — was never used. The cost was real:
14-crate publish order, version juggling, and crates.io's new-crate rate limit
turning the first publish into a multi-day exercise (the limit is anti-spam, but
it is friction every multi-crate first release pays).

The two architectural boundaries that *do* earn a crate split are: the **spine**
(`no_std`, dependency-free, consumed by the external EOS kernel) versus the
**runtime** tier (`std`, async, heavy deps); and isolating **heavy optional
dependencies** so a consumer compiles only what it uses. Neither requires
14 crates — features express "compile only what you use" within far fewer.

## Decision

Consolidate to **five published crates**; push heavy/optional dependencies
behind **features**.

| Crate | Tier | Absorbs | Feature-gated (heavy dep) |
|---|---|---|---|
| `themelio-foundation` | spine (`no_std`) | foundation + compliance + primitives | `compliance`, `primitives` (modules); `serde` |
| `themelio-runtime` | runtime | audit + clock + runtime + password + mfa + auth + tracing | `audit`(blake3) · `clock`(libc) · `password`(argon2) · `mfa`(subtle,getrandom) · `auth` · `tracing` + `tracing-tokio`(tokio) |
| `themelio-storages` | runtime | storage trait + memory + postgres backends | `memory` (default) · `postgres`(sqlx,chacha20poly1305,getrandom) |
| `themelio-apis` | runtime | the HTTP adapter | `axum`(axum,serde,serde_json,getrandom) |
| `themelio` | facade | re-exports | facade features forward to the above |

- **The spine keeps the name `themelio-foundation`.** EOS depends on it; the
  dependency line stays valid. `compliance` and `primitives` become opt-in
  modules so EOS / minimal consumers still pull only the core. With all features
  off the crate is `no_std` + `forbid(unsafe_code)` + dependency-free, unchanged.
- **`themelio-storages` and `themelio-apis` are plural *container* crates.** New
  backends (sqlite, …) and adapters (sidecar, …) are added as **features**, not
  new crates — the granularity that caused the friction does not return.
- **Heavy dependencies are optional, off by default.** `cargo tree` confirms a
  default build of each crate pulls none of blake3/argon2/libc/tokio/subtle/
  sqlx/axum; each appears only with its feature.
- **The facade's consumer-facing feature names are unchanged** (`compliance`,
  `primitives`, `audit`, `clock`, `password`, `mfa`, `auth`, `tracing`,
  `runtime`, `storage`, `storage-memory`, `storage-postgres`, `api-axum`); each
  now forwards to a feature on one of the five crates, so existing consumer code
  and the examples are unaffected.

## Consequences

- **Supersedes the crate enumeration in ADR 0001.** The spine/runtime *split*
  ADR 0001 established stands; only the crate count changes. The compliance
  matrix's per-crate test paths, the canary's adapter-idiom exclusions
  (`themelio-apis/`, `themelio-storages/`), the spine-purity job (one crate), and
  the publish order (foundation → runtime → storages → apis → facade) all move to
  the five-crate map.
- **EOS (separate repo):** its `themelio-foundation` dependency stays valid. If
  it used `themelio-compliance` / `themelio-primitives`, those types now live at
  `themelio_foundation::compliance` / `::primitives` and it enables the matching
  features. A one-time, cross-repo edit, tracked there.
- **crates.io:** the orphaned `themelio-primitives`, `-compliance`, `-audit`,
  `-clock` 0.6.0 (and the never-published storage/adapter names) are yanked;
  `themelio-foundation` re-publishes at 0.6.1 (an update, no new-crate limit).
  Five crates publish within crates.io's new-crate burst.
- **Version 0.6.1.** A pre-`1.0` crate-layout change is cheap now and would be a
  breaking mess after `1.0`; this is the time to do it.
- No compliance-matrix *content* changes — only test-file paths. No new
  primitive, no `review-register` entry.

## Why not fewer / more
- Fewer (e.g. fold runtime into the facade) would put `std`/async code in the
  spine's neighbour and blur the one boundary EOS depends on. Five is the floor
  that preserves spine-vs-runtime and isolates the heavy adapters/backends.
- More is what we had; lockstep versioning made the extra crates pure overhead.
