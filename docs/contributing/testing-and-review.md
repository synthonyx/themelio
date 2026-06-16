# Testing and review — the gates

Themelio has more gates than a typical library because the claims it makes
(compliance-by-construction) have to be *demonstrable*, not asserted. Here is
what each gate is for and when it runs.

## The compliance matrix is load-bearing

`docs/compliance.md` maps **regulation article → primitive → layer → test**. It
is not documentation that can drift — `themelio-compliance-matrix-test` enforces
it with two checks: every live (non-`PLANNED`) test reference in the matrix
exists on disk, and every on-disk `compliance_*.rs` / `proptest_*.rs` is
referenced live. The crate is `publish = false` and now runs in CI, so a change
that touches a `compliance_*.rs` / `proptest_*.rs` file or the matrix must keep
that test green — adding a compliance test without a matrix row, or deleting a
referenced test, fails the build.

- The **layer column** (spine / runtime / backend / adapter) prevents false
  end-to-end confidence: a requirement met "by the spine" holds in both a web
  service and the EOS kernel; one met "by a backend" holds only where that
  backend runs.
- Rows marked `PLANNED` have no test yet and must not be committed to the live
  matrix. Rows marked `[assumed]` have an unconfirmed mapping tracked in
  `docs/review-register.md`. The two are orthogonal.

Perform the compliance-matrix-sync review (below) whenever you add or move a
primitive or test.

## Database-backed tests (env-gated on `DATABASE_URL`)

Most compliance tests are pure and run anywhere. The durable backend behind
`themelio-storages`' `postgres` feature (ADR 0015) is the first whose compliance tests
need a *real* PostgreSQL — you cannot prove CRUDP, soft-delete/purge/tombstone,
and the retention sweep against a database without one. These tests are
**env-gated**: each reads the `DATABASE_URL` connection string from the
environment and **skips itself (passing) when it is unset**. So a plain local
`cargo test` and the preflight gate stay green on a machine with no database — the rows
are still in the matrix and the test files still exist (the matrix gate is
satisfied), they simply do not exercise Postgres unless pointed at one.

To run them for real locally, stand up a Postgres and export its URL:

```sh
# e.g. a throwaway container
podman run --rm -d -p 5432:5432 -e POSTGRES_PASSWORD=postgres --name themelio-pg postgres
export DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres
cargo test -p themelio-storages --features postgres
```

The backend calls `ensure_schema()` (idempotent `CREATE TABLE IF NOT EXISTS`), so
an empty database is enough; no migration step is needed to run the suite.

**CI runs them for real.** The pipeline provides a Postgres service and sets
`DATABASE_URL`, so on CI these tests connect and exercise the database rather than
skipping — that is where the live GDPR Art. 5(1)(e) backend rows are actually
proven against Postgres. When you add a database-backed compliance test, keep the
skip-when-unset guard so it does not break the no-database local run, and let CI
be the place it executes against a real DB.

## The review dimensions

Every change is reviewed along these dimensions before it lands. Each is a
distinct responsibility a reviewer — human or AI — performs; treat them as a
checklist, not as named tools:

| Dimension | Checks |
|---|---|
| tier discipline | spine purity, runtime leakage, adapter idioms in public APIs |
| Rust safety | `unsafe`, safe-math, `no_std`, panics in policy paths |
| compliance-matrix sync | the matrix stays in sync; `[assumed]`/`PLANNED` discipline |
| API stability | semver impact of public-API changes |
| docs | the relevant developer-guide chapter + contributor docs reflect the change |

Required to land: tier discipline + Rust safety always; compliance-matrix sync
for anything touching audit / time / classification / erasure / a matrix row;
API stability for public-API changes. If you run an AI assistant, it can take on
one or more of these review roles —
[`ai-assisted-development.md`](ai-assisted-development.md) shows how to wire them
up (the maintainer's Claude Code setup encodes them as subagents).

## The preflight gate and CI run the same matrix

The full local preflight gate is the local mirror of CI — run it before
declaring anything done to avoid churning the pipeline. Both run:

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets` (and `--all-features`) `-- -D warnings`
- `cargo doc --workspace --all-features --no-deps` with `-D warnings`
- `cargo build --workspace --all-features` (MSRV)
- `cargo deny --all-features check`
- the workspace tests, including the matrix test (`themelio-compliance-matrix-test`)
- **spine-purity** — each spine crate builds standalone with no default features
  and pulls no hosted-runtime dependency (`cargo tree` check)
- the **canary greps** — adapter-idiom leakage, committed AI artifacts, banned
  Substrate/Parity refs, pre-release version suffixes; each returns zero hits

CI clusters these: a fast `check` cluster (parallel), then a `test` cluster.

## The local pre-edit guard

A local pre-edit guard blocks an edit that would introduce
`std`/async/`tokio`/`unsafe` into a spine crate before it is written — a fast
tripwire so you find out at edit time, not at CI time, plus an on-edit formatter
that keeps formatting clean. This lives in the maintainer's AI-tool setup (and
can be wired into any assistant —
[`ai-assisted-development.md`](ai-assisted-development.md) shows how); it is a
convenience. The `spine-purity` CI job is the authoritative backstop.

## What a good change looks like

A primitive lands with: a mechanism-neutral name, the correct tier, a proving
test that asserts the regulatory contract (not just that the code runs), a
matrix row with the layer filled in, the relevant guide/contributor docs
updated, and every review dimension above clean. The add-a-primitive procedure
walks the full procedure.
