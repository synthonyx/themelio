# Release process

Themelio uses a **two-repo split**:

- **Gitea** (`git.synthonyx.com/synthonyx/themelio`) is the work repo.
  CI/CD (`.gitea/workflows/ci.yml`), pull requests, tags, day-to-day
  everything. Self-hosted; the matching container registry is
  `cr.synthonyx.com`.
- **GitHub** is a publish-only mirror, used at every release because
  crates.io's verified-publisher / OIDC flow is GitHub-tied. The mirror
  is one-way (Gitea → GitHub, push on tag) and **filtered** — see
  [ADR 0024](adr/0024-publish-github-mirror.md).

**The filtered mirror (ADR 0024).** On a release tag, the Gitea job
`.gitea/workflows/mirror.yml` builds a **clean snapshot** of the tag's tree
minus the sensitive trio — `CLAUDE.md`, `.claude/`, `.gitea/` — as a single
fresh orphan commit (not a filtered replay of history), and force-pushes it as
GitHub `main` plus the tag. The excluded paths therefore appear in **no GitHub
commit or history**. A guard step fails the job if any excluded path is still
present in the tree being pushed. The trio also carries an explicit
`exclude` at `[workspace.package]` so it cannot enter any crate tarball, and
the publish workflow re-checks every crate with `cargo package --list`.

Release is **human-gated by design.** The maintainer's AI-tooling setup
denies `cargo publish` and `git push` (e.g. `.claude/settings.json`);
tagging and publishing are deliberate human actions taken against a
green pipeline, never automated.

## Version tracks

| Track | Meaning |
|---|---|
| `0.x.y` (current) | **Pre-production.** The public API may break between minor versions (`0.x → 0.x+1`); patch bumps are non-breaking. All releases ship to crates.io. |
| `1.x.y` (future) | **Production-ready.** Semver-stable: breaking changes require a major bump. Reserved for the v1.0.0 regulatory scope — GDPR, NIS2, DORA, eIDAS 2.0, PSD2 SCA, ISO/IEC 27001, MiFID II, ECSPR — at production depth (API stability, test depth, security hardening, encryption-at-rest, incident reporting, real customer use). Reached when it is reached, not on a date. |

**Version-string policy:** plain `x.y.z` only. **No pre-release
suffixes** (no `-alpha.N`, no `-beta.N`, no `-rc.N`). The leading `0`
on the 0.x track already signals "not production-ready"; an extra
suffix is redundant and is banned (the `canary` CI job greps for it).

## Crates that publish on every release

The rebuild starts greenfield: only the **spine** plus the facade
exist today. Runtime-tier crates are added via the add-a-crate procedure
as their primitives land (the workspace `Cargo.toml` keeps them commented
until then). Keep this table in step with the workspace members.

Dependency order for `cargo publish` — a crate must be published only
after every crate it depends on:

| Group | Crates | Status |
|---|---|---|
| Spine | `themelio-foundation`, `themelio-primitives`, `themelio-compliance` | **present** |
| Infrastructure | `themelio-audit`, `themelio-clock`, `themelio-runtime`, `themelio-storage`, `themelio-password` | **present** |
| Infrastructure traits | `themelio-mfa` | **present** |
| Composition | `themelio-auth` | **present** |
| Infrastructure traits | `themelio-tracing` | **present** |
| Backends | `themelio-storage-memory` | **present** |
| Backends | `themelio-storage-postgres` | **present** |
| Adapters | `themelio-api-axum` | **present** |
| Adapters | `themelio-sidecar` | planned |
| Facade | `themelio` | **present** |

Within the spine, `themelio-foundation` and `themelio-primitives`
publish before `themelio-compliance` (which depends on foundation).
`themelio-audit`, `themelio-clock`, `themelio-runtime`,
`themelio-password`, and `themelio-tracing` depend only on
`themelio-foundation`, and
`themelio-storage` on `themelio-foundation` + `themelio-compliance`, so
they publish after the spine; `themelio-mfa` depends on
`themelio-foundation` + `themelio-audit`, so it publishes after audit;
`themelio-auth` depends on `themelio-foundation` + `themelio-password` +
`themelio-mfa`, so it publishes after both factors;
`themelio-storage-memory` publishes after `themelio-storage`; the
`themelio` facade publishes last.

`themelio-compliance-matrix-test` is workspace-only (`publish =
false`) and is never uploaded.

The Themelio DSL (`themelio-lang-*`) remains paused — see
[ADR 0021 — Pause Themelio DSL development](adr/0021-pause-lang.md).
Source is preserved on the `lang-park` branch.

## Cutting a release

1. Bump `version` in the workspace root `Cargo.toml` under
   `[workspace.package]`. Member crates inherit it. Also bump the
   internal-dep `version = "…"` strings under
   `[workspace.dependencies]` so the published crates pin each other
   at the new version (not just the `path`).
2. Update `CHANGELOG.md` with the new section (see existing entries
   for format).
3. Open a pull request on Gitea; the CI pipeline must be green
   end-to-end (see `.gitea/workflows/ci.yml`).
3a. **Confirm the version is publishable.** For every crate name, check
   crates.io and confirm the new version *exceeds* any version already
   published under that name (you cannot publish at or below an existing
   version); if not, pick the next free version. The publish workflow enforces
   this as a guard, but check it before tagging to avoid a half-published
   release. (The 0.6.0 rebuild is a hard break from the pre-rebuild 0.6.x of the
   same names — see the CHANGELOG.)
4. After merge to `main`, tag the release on Gitea:

   ```sh
   git tag v0.X.Y
   git push origin v0.X.Y
   ```

5. The tag drives the rest automatically — no manual GitHub push:
   - `.gitea/workflows/mirror.yml` force-pushes the **filtered clean snapshot**
     (minus `CLAUDE.md`/`.claude/`/`.gitea/`) plus the tag to GitHub. Requires
     one-time Gitea config: `GH_MIRROR_REMOTE` as a **Variable** (the GitHub repo
     URL — not sensitive, so it stays visible in logs) and `GH_MIRROR_TOKEN` as a
     **Secret**. The token needs **Contents: write _and_ Workflows: write**
     (fine-grained PAT scoped to this repo) — or the `repo` + `workflow` scopes on
     a classic PAT — because the snapshot pushes `.github/workflows/publish.yml`,
     and GitHub rejects workflow-file pushes from a token without it. Paste both
     without a trailing newline.
   - the tag arriving on GitHub triggers `.github/workflows/publish.yml`, which
     authenticates to crates.io with a token from the GitHub Actions secret
     **`CARGO_REGISTRY_TOKEN`** and runs `cargo publish` for every member crate
     **in dependency order** (`publish = false` crates are skipped). It guards
     first: the token is present, no sensitive file in any tarball, and the
     version exceeds crates.io. **One-time on GitHub:** add `CARGO_REGISTRY_TOKEN`
     (Settings → Secrets and variables → Actions) = a crates.io API token with
     **publish-new + publish-update** scope. (OIDC trusted publishing is the
     intended future hardening once every crate exists on crates.io — ADR 0024.)
   - The publish loop is **idempotent / resumable**: it skips any crate whose
     version is already on crates.io. The *first* release publishes many **new**
     crate names at once and can hit crates.io's **new-crate rate limit**
     (HTTP 429, "too many new crates… try again after …"); just re-run the
     workflow after the stated time and it continues with the crates not yet up,
     repeating per window until all are published. To do it in one pass, request a
     new-crate rate-limit increase from crates.io (help@crates.io / the rate-limit
     form) first. The limit only affects this first publish — later releases are
     updates, which aren't limited.
6. The leaf crate can be validated locally first as a smoke test:

   ```sh
   cargo publish --dry-run -p themelio-foundation
   ```

   The leaf is the only crate that can be fully dry-run-validated
   locally; downstream crates need crates.io to already hold their
   internal dependencies, so their dry-runs fail until each prior
   crate is actually published.

`Cargo.lock` is committed for reproducible CI builds. `cargo publish`
strips it from the uploaded crate, so downstream consumers get a fresh
resolution against the lockfile's compatible versions.

## Pre-tag checklist

Before tagging any release, every one of these must be green. CI runs
the same matrix (`.gitea/workflows/ci.yml`); running it locally first
avoids churn against the pipeline.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test --workspace --all-features --examples
cargo deny --all-features check
RUSTDOCFLAGS="-Dwarnings" cargo doc --workspace --all-features --no-deps

# Spine purity — the architectural law. Each spine crate builds
# standalone with no default features and pulls no hosted-runtime dep.
cargo build -p themelio-foundation  --no-default-features
cargo build -p themelio-compliance  --no-default-features
cargo build -p themelio-primitives  --no-default-features
for c in themelio-foundation themelio-compliance themelio-primitives; do
  cargo tree -p "$c" -e normal --no-default-features \
    | grep -iE '\b(tokio|axum|sqlx|hyper|tower|wasmtime)\b' \
    && { echo "SPINE LEAK: $c"; exit 1; } || true
done
```

The load-bearing matrix gate (runs in CI, and `cargo test --workspace`
covers it):

```sh
cargo test -p themelio-compliance-matrix-test
```

Plus the leaf publish smoke test:

```sh
cargo publish --dry-run -p themelio-foundation
```

And the canary greps (the `canary` CI job runs these; each returns
zero hits):

```sh
# Adapter-idiomatic leakage in *code signatures* (crate sources only; prose
# in README/docs naming the idioms to explain the rule is not a leak).
grep -RnE '\b(axum::|hyper::|sqlx::|tonic::|tower::|hyperlocal::)' \
  crates/themelio*/src/ \
  | grep -v 'crates/themelio-api-axum/' \
  | grep -v 'crates/themelio-storage-postgres/' \
  | grep -v 'crates/themelio-sidecar/'

# Committed AI-tool artifacts.
git ls-files --ignored --exclude-standard -c

# Substrate-ecosystem references (outside the licence files / lockfile, the
# gate's own homes, and the two docs that document this grep).
git ls-files | grep -vE '^(LICENSE-APACHE|LICENSE-MIT|Cargo\.lock|\.claude/|\.gitea/|docs/release-process\.md|docs/contributing/testing-and-review\.md|docs/contributing/ai-assisted-development\.md|docs/contributing/ai-examples/)' \
  | xargs grep -nE '[Ss]ubstrate|\b[Pp]allets?\b|\bFRAME\b|frame_(system|support)|construct_runtime|parameter_types|parity-scale|parity_scale|\bParity\b'

# Pre-release version-string suffixes.
git ls-files | grep -vE '^(CHANGELOG\.md|docs/adr/)' \
  | xargs grep -nE '"[0-9]+\.[0-9]+\.[0-9]+-(alpha|beta|rc)'

# The library never depends on or references a boilerplate (ADR 0023):
# dependencies are one-way, boilerplate -> library. Scoped to the library.
grep -RnE 'boilerplates/' crates/
```
