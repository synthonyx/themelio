# OpenCode starter

A starting point for contributing to Themelio with [OpenCode](https://opencode.ai).
**Adapt it to taste and to the current OpenCode schema** — this is a template,
not policy.

## Use it

1. Copy [`../AGENTS.md`](../AGENTS.md) to the repository root as `AGENTS.md` —
   OpenCode reads it for project instructions (the architectural law, the flow,
   the review dimensions, the gates).
2. Merge `opencode.json` here into your OpenCode config. It:
   - points OpenCode at `AGENTS.md` + `docs/architecture.md` via `instructions`;
   - defines the four review **subagents** (layering, Rust-safety,
     compliance-matrix, API-stability) that mirror Themelio's review dimensions —
     the same responsibilities the maintainer's Claude Code setup wires as
     `.claude/agents/`.

The fifth dimension — **docs** — is a step in the flow rather than a reviewer:
update the relevant `docs/guide/` chapter and the `docs/contributing/` material
in the same change.

## Run the gate

OpenCode doesn't need a special command for the preflight gate — run the same
checks `docs/contributing/testing-and-review.md` lists (fmt, clippy incl.
`--all-features`, the workspace tests, the compliance-matrix test, `cargo deny`,
docs, the spine-purity check, and the canary greps) before declaring anything
done. They're the same checks CI runs, regardless of which assistant produced
the diff.
