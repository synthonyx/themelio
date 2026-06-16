# Themelio documentation

Themelio's documentation is three layers, because the generated API reference
cannot teach a mental model or onboard a maintainer on its own:

1. **API reference — rustdoc.** Per-item, generated (`cargo doc`). What a type
   or function *is*. Not in this tree; build it locally.
2. **Developer guide — [`guide/`](guide/).** For developers *using* Themelio to
   build services. The philosophy, the idioms, and how to do the common things.
   Start at [`guide/philosophy.md`](guide/philosophy.md).
3. **Contributor onboarding — [`../CONTRIBUTING.md`](../CONTRIBUTING.md) +
   [`contributing/`](contributing/).** For people (and agents) working *on*
   Themelio. Where everything lives, the conventions and *why* they exist, the
   testing/review model, and the decisions.

## Where to go

| You want to… | Read |
|---|---|
| Understand the architecture | [`architecture.md`](architecture.md) |
| Build a service on Themelio | [`guide/`](guide/) |
| Integrate a Synthonyx product (EOS, Linux, Compass, Sovereign) | [`consuming-themelio.md`](consuming-themelio.md) |
| Contribute or maintain | [`../CONTRIBUTING.md`](../CONTRIBUTING.md) |
| Contribute with an AI coding assistant | [`contributing/ai-assisted-development.md`](contributing/ai-assisted-development.md) |
| See how a regulation maps to a primitive + test | [`compliance.md`](compliance.md) |
| Understand a past decision | [`adr/`](adr/) |
| Know what's assumed and unconfirmed | [`review-register.md`](review-register.md) |
| Know what's next | [`roadmap.md`](roadmap.md) |
| Look up a term | [`glossary.md`](glossary.md) |
| Release | [`release-process.md`](release-process.md) |

The reference for *what is true* is the code plus `architecture.md`,
`CLAUDE.md`, and the ADRs. The guide and contributor docs explain and teach;
where they ever disagree with those, those win, and the doc is the bug.
