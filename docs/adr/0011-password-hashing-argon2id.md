# ADR 0011 — Password hashing (Argon2id), concrete-only

- Status: accepted
- Date: 2026-06-09

## Context

M4 needs the authentication knowledge factor: a way to store and verify
passwords. It serves four framework rows (GDPR Art. 32, DORA Art. 9, ISO 27001
A.8.5, the ENISA crypto guideline) and is the building block the later MFA and
auth-flow increments compose. The questions: where it lives, whether it is a
swappable port, how plaintext is handled, and how failure is reported.

## Decision

A new runtime-tier crate `themelio-password` providing a **concrete**
`Argon2Password` (Argon2id, version 0x13 / v19), not a spine port.

- **Concrete, not a port.** Like `SystemClock` implements the spine `Clock`
  port without password being one, `Argon2Password` is a concrete runtime type.
  Rule of three: a swappable `Password`/`PasswordHasher` port waits for a second
  real hasher. Password hashing is a hosted concern (heavy dep, OS entropy), so
  nothing about it belongs in the spine today.
- **Plaintext is `Secret<Vec<u8>>`** (ADR 0007) — zeroized on drop, redacted
  `Debug`, never serialised. `hash`/`verify` take `&Secret<Vec<u8>>`; the crate
  never logs or serialises the plaintext. (`Secret<String>` is not available —
  the spine's `Zeroize` covers `Vec<u8>`, not `String`.)
- **Typed errors, no panics.** `verify` returns `Result<(), PasswordError>`: a
  wrong password is `Err(PasswordError::Mismatch)`, a malformed stored hash is
  `Err(PasswordError::Malformed)`, and a hashing failure is
  `Err(PasswordError::Hashing)`. `PasswordError` is `#[non_exhaustive]` and
  implements `Display` + `std::error::Error`; the upstream `argon2` error type
  never appears in the public surface (GDPR Art. 32 — typed errors not panics).
- **Argon2id v19 with library defaults** (`Argon2::default()`). The cost
  parameters are the upstream OWASP-aligned defaults — a deliberate, revisitable
  choice, not an unconfirmed regulatory mapping, so no `review-register` entry.
- **No spine RNG port.** Salt randomness uses the runtime OS RNG (via
  `argon2`/`password-hash`). An entropy port waits for a second consumer.
- **Synchronous.** Hashing is CPU-bound; like `themelio-audit`/`-clock`, the
  crate takes no async runtime.

## Consequences

- `themelio-password` depends only on the spine (`themelio-foundation` for
  `Secret`) plus `argon2`; its dependency tree is permissive-licensed (passes
  `cargo deny`). It is gated behind the facade's `password` feature.
- The stored hash is the PHC string (`$argon2id$v=19$…`); `verify` is
  constant-time (the `argon2` crate's verifier).
- `themelio-mfa` (possession factor) and `themelio-auth` (PSD2 SCA orchestration
  of password + MFA) build on this in later increments. The matrix's PSD2 and
  MFA rows stay `PLANNED` until then.
- Add to `docs/adr/README.md`.
