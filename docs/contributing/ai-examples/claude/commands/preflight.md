---
description: Run the full pre-tag / pre-merge checklist (the same gates CI runs)
allowed-tools: Bash(cargo:*), Bash(grep:*), Bash(git:*), Bash(rustup:*)
argument-hint: (no args)
---

Run Themelio's complete quality gate locally — the same matrix CI runs, so
running it first avoids churn against the pipeline. Run each step, report
pass/fail per step, and stop at the first failure with the exact command and
output so it can be fixed.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test --workspace --all-features --examples
cargo test -p themelio-compliance-matrix-test
cargo deny --all-features check
RUSTDOCFLAGS="-Dwarnings" cargo doc --workspace --all-features --no-deps
```

Then the spine-purity check — confirm the spine crate pulls no std/async/tokio
(`themelio-foundation`, with its `compliance`/`primitives` modules off):

```sh
cargo tree -p themelio-foundation -e normal --no-default-features 2>/dev/null \
  | grep -iE '\b(tokio|axum|sqlx|hyper|tower|wasmtime)\b' && echo "SPINE LEAK" || echo "spine clean"
```

Then the canary greps (each must return zero hits — run `/canary` or inline):

```sh
grep -RnE '\b(axum::|hyper::|sqlx::|tonic::|tower::|hyperlocal::)' \
  crates/themelio*/src/ \
  | grep -v 'crates/themelio-apis/' \
  | grep -v 'crates/themelio-storages/' \
  | grep -v 'crates/themelio-sidecar/'

git ls-files --ignored --exclude-standard -c

git ls-files | grep -vE '^(LICENSE-APACHE|LICENSE-MIT|Cargo\.lock|\.claude/|\.gitea/|docs/release-process\.md|docs/contributing/testing-and-review\.md|docs/contributing/ai-assisted-development\.md|docs/contributing/ai-examples/)' \
  | xargs grep -nE '[Ss]ubstrate|\b[Pp]allets?\b|\bFRAME\b|frame_(system|support)|construct_runtime|parameter_types|parity-scale|parity_scale|\bParity\b' 2>/dev/null

git ls-files | grep -vE '^(CHANGELOG\.md|docs/adr/)' \
  | xargs grep -nE '"[0-9]+\.[0-9]+\.[0-9]+-(alpha|beta|rc)' 2>/dev/null

# The library never depends on or references a boilerplate (ADR 0023):
# dependencies are one-way, boilerplate -> library. Scoped to the library.
grep -RnE 'boilerplates/' crates/ 2>/dev/null
```

Report a final summary: every gate green = ready to tag/merge; otherwise list
the failing gates. Do not tag or push — that is a human decision (see the
`cutting-a-release` skill).
