# ADR 0013 — Auth SCA flow (library-mediated, stateless)

- Status: accepted
- Date: 2026-06-09

## Context

Password (ADR 0011, knowledge factor) and MFA (ADR 0012, possession factor)
exist. PSD2 Strong Customer Authentication (Art. 4(1)(a)) requires composing the
two into one login flow, and Art. 6 (independence) requires that the flow not
leak — via response or timing — whether a given email is a registered user.
`themelio-auth` is that composition. The questions: how it touches the rest of
the system (audit, clock, credential storage), and how it stays constant-time.

## Decision

A new runtime-tier crate `themelio-auth` with a **library-mediated, stateless**
`Auth<M: MfaMechanism>` composing a concrete `Argon2Password` (knowledge) and a
generic `M` (possession).

- **Library-mediated.** `Auth` takes `now: TrustedInstant` and a
  `CorrelationId`, and **returns** `AuditRecord`s for the caller to append to its
  own `AuditLogger` — the same shape as a module calling `cx.record`. `Auth`
  owns no clock, no audit sink, and no session store, so it depends only on
  `-foundation` + `-password` + `-mfa` (no `-runtime`/`-clock`/`-audit`).
- **Stateless.** `login_initiate` returns a `LoginPending` (subject + MFA
  challenge + deadline) the caller persists; `login_complete` takes it back.
  Where that pending state is stored is product policy.
- **Credential lookup is the caller's** (per `consuming-themelio`: identity is
  Keycloak/LDAP/product). The caller passes `Option<StoredCredential>`; `Auth`
  never stores or queries credentials.
- **Constant-time unknown-subject path (Art. 6).** A *known* subject with a wrong
  password runs a full `Argon2Password::verify`; an *unknown* subject runs a full
  `Argon2Password::hash` (a warmup of equivalent cost) whose result is discarded.
  Both do exactly one Argon2 operation, so timing does not reveal whether the
  email exists, and both yield the indistinguishable `Rejected` outcome.
- **TTL** via a `deadline` (a `WallClock` cutoff) computed `now + ttl` with safe
  math (`checked_add`, saturating to far-future on overflow); `login_complete`
  rejects `now > deadline` as `AuthError::Expired`.
- **Typed errors, no panics.** `AuthError { Expired, MfaMismatch, MfaUnavailable
  }`, `#[non_exhaustive]`, `Display` + `core::error::Error`. A wrong password /
  unknown email is *not* an error — it is the `Rejected` outcome (so the two are
  indistinguishable); errors are the system/timeliness failures.
- **No secret in records.** The login records carry only the action label,
  attributed `OriginSnapshot` (claimed email at initiate, resolved subject at
  complete), time, and correlation — never the password or the code.

## Consequences

- `Auth` is fully testable with a fixed `TrustedInstant` and a fake logger (the
  caller's), and pulls only internal crates (no new third-party dep).
- ECSPR investor onboarding (which also gates behind `Auth`) is `[assumed]`
  (RR-3) and deferred to its own increment; that matrix row stays `PLANNED`.
- A `PasswordVerifier` / credential-store port is **not** introduced (rule of
  three) — `Auth` uses `Argon2Password` concretely and takes credentials by
  value.
- Add to `docs/adr/README.md`.
