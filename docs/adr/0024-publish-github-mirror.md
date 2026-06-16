# ADR 0024 — Publishing, the filtered GitHub mirror, and security exclusions

- Status: Accepted
- Date: 2026-06-12

> **Amendment (2026-06-15) — publish auth.** The Decision below specifies the
> crates.io **OIDC verified-publisher** flow. In practice the **first** publish
> uses a crates.io API token stored as the GitHub Actions secret
> `CARGO_REGISTRY_TOKEN`: Trusted Publishing cannot be pre-registered for crate
> names that do not yet exist on crates.io (and the rebuild introduces new crate
> names), so the bootstrap publish needs a token. OIDC trusted publishing remains
> the intended hardening once every crate exists on crates.io and a Trusted
> Publisher is configured per crate; `publish.yml` switches back to it then.

> **Numbering.** Next free number after the boilerplate ADR; confirm against your
> tree and add to `docs/adr/README.md`.

## Context

We are beginning to publish to crates.io (workspace version 0.6.0). crates.io's
verified-publisher / OIDC flow is GitHub-tied, so a GitHub presence is required
to publish, while the work repository lives on Gitea (`git.synthonyx.com`).

The work repo contains material that should not be public:

- `CLAUDE.md` and `.claude/` — the AI-assisted development methodology, agents,
  skills, commands, and hooks. Internal process and IP.
- `.gitea/` — internal CI, which references internal infrastructure (the private
  container registry) and is Gitea-specific.

A full `git push --mirror` would expose all three **and their entire history** on
a public repository; excluding them via `.gitignore` does not help once they are
in history. This must be solved before the first publish.

The engineering docs (`docs/`, including the ADRs and the compliance matrix) are
*not* excluded — publishing the architecture and decision records is part of the
"no black box, auditable" positioning, and supports rather than undermines the
compliance story.

## Decision

**GitHub is a one-way, filtered publish mirror — not a full git mirror.**

- On a release tag in Gitea, a sync job produces a **clean snapshot**: the repo
  tree minus `CLAUDE.md`, `.claude/`, and `.gitea/` (and any future internal-only
  paths), and pushes that snapshot as GitHub's state plus the tag. The excluded
  paths never appear in any GitHub commit or in history — the snapshot is a fresh
  state, not a filtered replay of development history. Gitea remains the
  canonical source; GitHub is only the publish vehicle.
- `.github/workflows/publish.yml` is kept in the repo. Gitea ignores `.github/`;
  on GitHub it triggers on a `v[0-9]+.[0-9]+.[0-9]+` tag and runs `cargo publish`
  for each member crate in dependency order via the OIDC verified-publisher flow.
  Each platform's CI directory is dormant on the other; the sync strips only the
  sensitive trio.
- **Crate-tarball exclusion is a separate concern.** `cargo publish` packages
  per-crate from each crate's directory, so root-level `CLAUDE.md`/`.claude/`/
  `.gitea/` are not bundled into any crate anyway; nonetheless declare an explicit
  `exclude` at the workspace/crate level and verify every crate with
  `cargo package --list` before publishing.
- **Belt-and-suspenders guard.** The sync fails if any excluded path would reach
  GitHub; the pre-publish check fails if `cargo package --list` shows a sensitive
  file in any tarball.

**Strict versioning.** The workspace `[workspace.package].version` is the single
source of truth (now 0.6.0); all member crates inherit it and internal
dependencies pin to it, so a published crate references its siblings at the exact
version. `0.x.y` is pre-production (the public API may break on minor bumps);
`1.0.0` is reserved for the production-ready state, which **includes proper
testing** — it is reached when the library is well-tested and deemed production
ready, not on a schedule.

**Human-gated release.** Tagging is a human action against a green pipeline. The
agent prepares the workflows and config but is denied `git push` and
`cargo publish` (`.claude/settings.json`); the automated publish runs in GitHub
Actions from the human-pushed tag, not via the agent.

## Consequences

- GitHub history is a series of release snapshots, not a faithful development
  history — acceptable, because GitHub is the publish vehicle and Gitea is
  canonical. (If richer GitHub history is ever wanted, a filtered history replay
  via `git-filter-repo` is the more complex alternative; not adopted now.)
- The sensitive files live only on Gitea and reach neither GitHub nor any crate
  tarball.
- Boilerplates (`publish = false`, ADR 0023) are pushed to GitHub as public
  demonstrations but never published to crates.io.
- **Before the first publish:** confirm each crate name's 0.6.0 *exceeds* any
  version already on crates.io (you cannot publish at or below an existing
  version), and record the rebuild's API break from the pre-rebuild 0.6.x in the
  CHANGELOG.
- `docs/release-process.md` and the `cutting-a-release` skill are updated to
  describe the filtered mirror and the publish flow.
- This ADR documents the mirror/infra mechanics; if those are considered
  internal, move it (and future infra ADRs) to an excluded `docs/internal/`
  path. Left in the normal series by default.