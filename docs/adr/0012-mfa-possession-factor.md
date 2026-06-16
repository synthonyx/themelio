# ADR 0012 — MFA possession factor (email code)

- Status: accepted
- Date: 2026-06-09

## Context

PSD2 SCA needs a second (possession) factor to compose with the password
knowledge factor (ADR 0011). M4 adds `themelio-mfa`: a possession factor and the
abstraction the later `themelio-auth` flow will orchestrate. It serves DORA
Art. 9, NIS2 Art. 21(2)(j), PSD2 SCA Art. 4(1)(b)/5/6, and the ENISA guideline.

## Decision

A new runtime-tier crate `themelio-mfa` with a `MfaMechanism` trait and one
concrete `EmailCodeMechanism` — mirroring the `AuditLogger` (abstraction) /
`FileAuditLogger` (concrete, pins `Blake3`) split.

- **`MfaMechanism` trait** — the possession-factor abstraction
  `themelio-auth` will compose over (mechanism-agnostic): `issue()` returns the
  secret to deliver plus a `Challenge` to persist; `verify(challenge, response)`
  checks a submitted response. Two associated types (`Challenge`, `Error`).
- **`EmailCodeMechanism`** — an email-delivered numeric code. It pins `Blake3`
  (the spine `Hasher` port's hosted default, ADR 0003), like `FileAuditLogger`.
- **Code generation** — an OS-RNG (`getrandom`) numeric code, length clamped to
  the supported `4..=9` digits (so a degenerate empty code cannot be issued),
  **zero-padded by construction** (each position is a decimal digit, so leading
  zeros are preserved). Rejection sampling avoids modulo bias; digit math uses
  `wrapping_div`/`wrapping_add` (no bare arithmetic).
- **Storage** — only `H(code ‖ salt)` is persisted (`EmailChallenge`, the
  persistence surface, exposes the hash width-agnostically as `&[u8]` so the
  stored format is not pinned to a digest size — mirroring the `Hasher` port's
  hash-agility); the plaintext code is a `Secret<Vec<u8>>` (zeroized on drop, ADR
  0007), never persisted or logged. A **fast** hash (Blake3) is the right choice
  here — unlike a password, an email code is high-cost-to-obtain, **ephemeral,
  single-use, and rate-limited**, so the slow-hash rationale (Argon2) does not
  apply; the matrix specifies a plain `H(code ‖ salt)`.
- **Dynamic linking (PSD2 Art. 5)** — a fresh per-challenge random salt is mixed
  into the hash, binding each hash to its challenge.
- **Constant-time verify (PSD2 Art. 6)** — `verify` compares via
  `subtle::ConstantTimeEq`, never a short-circuiting `==`, so verification time
  does not leak how much of the code matched.
- **Typed errors, no panics** — `MfaError { Mismatch, Rng }`,
  `#[non_exhaustive]`, `Display` + `core::error::Error`.
- **Synchronous** — like `-password`/`-audit`, no async runtime. Code *delivery*
  (email) and *expiry/TTL* are the consuming product's / `themelio-auth`'s
  concern, not this crate's.

## Consequences

- `themelio-mfa` depends on the spine (`themelio-foundation`: `Secret`, the
  `Hasher` port) and the runtime sibling `themelio-audit` (`Blake3`), plus
  `subtle` + `getrandom` — all permissive-licensed (passes `cargo deny`). Gated
  behind the facade `mfa` feature.
- `themelio-auth` (next increment) composes `verify_password` + a
  `MfaMechanism`, adds the constant-time unknown-subject warmup, and owns TTL —
  its matrix rows stay `PLANNED`.
- Add to `docs/adr/README.md`.
