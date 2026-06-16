# Contributing with AI assistance

Themelio is built with heavy AI assistance, and contributions made with an AI
coding assistant are welcome. This guide is **tool-neutral**: it describes the
recommended setup and flow in terms any assistant can follow — Claude Code,
OpenAI Codex, OpenCode, Cursor, Gemini CLI, or whatever you use. Nothing here is
mandatory; it is the workflow that keeps changes landing cleanly against this
project's gates.

The maintainer's own setup happens to be Claude Code — its live configuration is
committed (`CLAUDE.md` + `.claude/`) and doubles as a worked reference. But the
project does not assume any particular tool, and **the gates are identical
whoever (or whatever) writes the code** — CI enforces them regardless.

## The human/AI boundary

AI assists; humans own the decisions. Concretely:

- **Humans own** architectural decisions (recorded as ADRs in `docs/adr/`),
  what lands (the merge), and **releases** — tagging and publishing are
  deliberate human actions against a green pipeline, never automated (the
  maintainer's tooling even denies `cargo publish` / `git push` to the
  assistant; see `docs/release-process.md`).
- **AI assists** with planning, implementation, review, and keeping docs in
  sync — always against the same gates a human contribution faces.

If a task conflicts with the architectural law (below), the right move — for a
human or an assistant — is to **stop and flag it**, not to work around it.

## The recommended flow

1. **Read first.** `docs/architecture.md` (the reference), the relevant ADRs,
   and — for compliance work — `docs/compliance.md`. The enforceable rules are
   in `CLAUDE.md` (and mirrored tool-neutrally in the example `AGENTS.md`).
2. **Scope before coding.** Break the work into small, reviewable, individually
   testable steps; decide the **tier and crate** each belongs in; record any
   non-trivial design choice as an ADR *before* implementing. (This is the
   "milestone-kickoff" practice — see `docs/roadmap.md`.)
3. **Implement** the smallest slice that proves the capability, spine logic
   first (it is host-testable and proves the compliance concept before I/O).
4. **Review against the dimensions** (below) before declaring anything done.
5. **Run the full preflight gate** — the same matrix CI runs (see
   `docs/contributing/testing-and-review.md` for the exact commands): fmt,
   clippy (incl. `--all-features`), the workspace tests, the compliance-matrix
   test, `cargo deny`, docs, the spine-purity check, and the canary greps.
6. **Update the docs** in the same change: the relevant `docs/guide/` chapter
   and the `docs/contributing/` material.

## The review dimensions

These are **responsibilities**, not features of any one tool. In Claude Code
they are subagents (`.claude/agents/`); in another assistant they are roles you
prompt for, or simply a checklist you (or a reviewer) work through. Either way,
a change is not done until each relevant dimension is clean:

- **Tier discipline** — the spine stays `no_std`, synchronous, dependency-free,
  `forbid(unsafe_code)`; no runtime-tier or adapter idiom leaks into it or into
  a user-facing API; dependencies point inward only.
- **Rust safety** — no bare integer arithmetic (safe-math), `unsafe` only with a
  stated invariant (and never in the spine), no panics in policy paths, typed
  errors, time/RNG/hashing only through their ports.
- **Compliance-matrix sync** — every compliance test is referenced and every
  referenced test exists; new mappings are confirmed or marked `[assumed]` with
  a `docs/review-register.md` entry.
- **API stability** — public-API changes are assessed for semver impact (the
  spine is pinned by external consumers, so it is held strictly).
- **Docs** — the guide and contributor docs reflect what changed.

## The rules everyone obeys

Independent of tool, every change is held to:

- **The architectural law** — the two-tier split, spine purity, no
  framework-named types in the spine, the rule of three. The full statement is
  in `CLAUDE.md` (and the example `AGENTS.md`).
- **The load-bearing compliance matrix** (`docs/compliance.md`) — enforced by
  `cargo test -p themelio-compliance-matrix-test`.
- **Safe math, typed errors, ports for time/hashing** — enforced by clippy and
  review.
- **The canary** — no adapter-idiom leakage, no committed AI-tool junk, no
  banned-ecosystem references, no pre-release version suffixes.

CI runs all of this. An assistant that helps you stay inside it saves a
round-trip; an assistant that ignores it just moves the failure to the pipeline.

## Setting up your AI tool

Copy the starting points in [`ai-examples/`](ai-examples/) and **amend them as
you see fit** — they are templates, not policy. They are snapshots; the live
source of truth is the repo-root `CLAUDE.md` + `.claude/`.

- **Claude Code** — reads `CLAUDE.md` at the repo root plus `.claude/`
  (subagents, skills, slash commands, hooks). The maintainer's live setup is
  already committed, so it works out of the box; `ai-examples/CLAUDE.md` and
  `ai-examples/claude/` reproduce representative pieces as adaptable templates.
- **OpenAI Codex, OpenCode, Cursor, Gemini CLI, …** — these read an `AGENTS.md`
  at the repo root. Copy [`ai-examples/AGENTS.md`](ai-examples/AGENTS.md) there;
  it carries the architectural law, the flow, the review dimensions, and the
  gates in tool-neutral form. For OpenCode, [`ai-examples/opencode/`](ai-examples/opencode/)
  shows how to wire the review dimensions as subagents and point the tool at
  `AGENTS.md`.

Whichever tool you pick, the review dimensions and the preflight gate are the
same — the examples just save you from wiring them by hand.
