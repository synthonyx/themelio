# AI-assistant config examples

Starting-point configs for contributing to Themelio with an AI coding
assistant. **Copy what fits your tool and amend it freely** — these are
templates, not policy. See [`../ai-assisted-development.md`](../ai-assisted-development.md)
for the workflow they support.

These files are **snapshots for convenience**. The live source of truth is the
repository root: `CLAUDE.md` and `.claude/`. If an example here disagrees with
the live config or `docs/architecture.md`, the live config wins.

## What's here, and where it goes

| Example | Tool(s) | Copy to |
|---|---|---|
| `AGENTS.md` | OpenAI Codex, OpenCode, Cursor, Gemini CLI — anything that reads `AGENTS.md` | repo root as `AGENTS.md` |
| `CLAUDE.md` | Claude Code | repo root as `CLAUDE.md` (the live one is already there) |
| `claude/skills/` | Claude Code | `.claude/skills/` |
| `claude/agents/` | Claude Code | `.claude/agents/` |
| `claude/commands/` | Claude Code | `.claude/commands/` |
| `opencode/` | OpenCode | your OpenCode config (see its README) |

`claude/` here holds **one representative example of each kind** (a skill, a
review subagent, a slash command) so you can see the shape. The maintainer's
**full working set** lives in the repo-root `.claude/` — copy from there for the
complete setup.

## The idea

Whatever tool you use, two things stay constant: the **review dimensions** (tier
discipline, Rust safety, compliance-matrix sync, API stability, docs) and the
**preflight gate** (the same matrix CI runs). The Claude Code examples wire those
as subagents + slash commands; the `AGENTS.md` + OpenCode examples wire the same
responsibilities for other tools. Pick your tool, copy the matching pieces, and
adapt — the gates don't care which assistant produced the diff.
