# Logging a user in

The two previous chapters each built one half of a login. [Hashing
passwords](passwords.md) gave you the *knowledge* factor — proving the user
knows a secret. [A second factor](mfa.md) gave you the *possession* factor —
proving they control a channel a one-time code was sent to. A knowledge factor
and a possession factor, independent of each other, are exactly the two elements
that strong customer authentication asks for. This chapter is the capstone: it
composes the two into a single SCA login flow with `themelio-runtime`'s `auth`
module, behind the facade's `auth` feature:

```toml
[dependencies]
themelio = { version = "0.1", features = ["auth"] }
```

Read those two chapters first — this one assumes you know that a password
crosses the API as a `Secret<Vec<u8>>` and verifies in constant time, and that
an MFA mechanism issues a code to deliver and a challenge to persist. `Auth` does
not re-explain either factor; it orchestrates them.

## What `Auth` is, and what it leaves to you

`Auth<M: MfaMechanism>` pairs a concrete `Argon2Password` (the knowledge factor)
with any `MfaMechanism` (the possession factor — `EmailCodeMechanism` today, an
SMS or authenticator mechanism later, without `Auth` changing). It is a runtime-
tier crate, but a deliberately thin one: it owns no clock, no audit sink, and no
session or credential store. Those are not its concerns, and that is the whole
design.

Two principles drive the shape of the API, and both are worth holding onto
before you read the calls:

- **Library-mediated, not self-driving.** `Auth` does not read the clock and does
  not write to an audit log. You pass it the current time as a `TrustedInstant`,
  and it *returns* an `AuditRecord` for you to append to your own `AuditLogger` —
  the same shape as a module calling `cx.record` in [Composing a
  service](composing-a-service.md). You wire the clock and the audit sink; `Auth`
  stays free of them, so it depends only on the spine plus the two factor crates,
  with no coupling to the runtime, clock, or a particular audit instance.
- **Stateless across the two calls.** A login is two round trips separated in
  time — first you challenge, then the user answers. `Auth` holds nothing between
  them. `login_initiate` hands you back a `LoginPending` value; you persist it
  wherever your sessions live, and hand it back to `login_complete`. Where that
  pending state is stored is your policy, not the library's.

Credential lookup is yours, too. Identity in a Synthonyx product is Keycloak,
LDAP, or whatever the product chose (see
[`consuming-themelio.md`](../consuming-themelio.md)); `Auth` never queries or
stores credentials. You look the user up by email and pass the result —
`Option<StoredCredential>`, `None` if there is no such user — into
`login_initiate`. That `Option` is load-bearing for the anti-enumeration
property below, so resist the urge to short-circuit on `None` yourself.

## The two-call flow

A login is initiate, then complete, with the user's inbox in between.

```rust
use themelio::auth::{Auth, LoginOutcome};
use themelio::mfa::EmailCodeMechanism;

let auth = Auth::new(EmailCodeMechanism::new(6)); // 6-digit second factor

// --- Call one: initiate ---------------------------------------------------
// You looked the email up in your own identity store first.
let stored: Option<StoredCredential> = identity_store.lookup(&email);

let (outcome, record) = auth.login_initiate(now, correlation, &email, &password, stored);
audit.record(record)?; // the initiate AuditRecord — log it either way

match outcome {
    LoginOutcome::Challenged { subject, code, pending } => {
        email_to_user(subject, code);     // the Secret<Vec<u8>> code — send, never store
        session_store.put(pending);       // the LoginPending — persist, never the code
    }
    LoginOutcome::Rejected => deny(),      // wrong password OR unknown email — indistinguishable
}

// ... time passes; the user reads the code and submits it ...

// --- Call two: complete ---------------------------------------------------
let pending = session_store.take(&session_id);
let (result, record) = auth.login_complete(now, correlation, &pending, response);
audit.record(record)?; // the complete AuditRecord — log it either way

match result {
    Ok(authenticated)               => grant_session(authenticated),
    Err(AuthError::Expired)         => ask_to_restart(),   // the code aged out
    Err(AuthError::MfaMismatch)     => reject(),           // wrong code
    Err(e)                          => log_and_fail(e),    // non_exhaustive
}
```

`login_initiate(now, correlation, email, password, stored)` checks the password
and, only on success, issues an MFA challenge. It returns a `LoginOutcome` plus
the `AuditRecord` for the initiate step:

- `Challenged { subject, code, pending }` — the password was right. `code` is the
  `Secret<Vec<u8>>` you email; `pending` is the `LoginPending` you persist. As in
  the MFA chapter, these two go to opposite places and the `Secret` wrapper makes
  the wrong move awkward.
- `Rejected` — the login does not proceed. Crucially this is *not* an error and
  *not* split by reason: a wrong password and an unknown email both land here,
  identically (see below).

`login_complete(now, correlation, &pending, response)` checks the challenge's TTL
deadline and verifies the MFA response. It returns `Result<Authenticated,
AuthError>` plus the `AuditRecord` for the complete step. `Authenticated` is the
proof both factors passed; the errors are covered under the typed-error section.

In both calls you append the returned record to your audit log regardless of the
outcome — a rejected login is exactly the event a regulator wants on the chain.
The records carry the action, the attributed origin (the claimed email at
initiate, the resolved subject at complete), the time, and the correlation —
never the password and never the code.

## Why an unknown email looks exactly like a wrong password

PSD2 Art. 6 wants the factors independent and the flow non-leaky: an attacker
must not be able to learn *whether an email is registered* by probing the login.
That is an enumeration attack, and it has two channels — the response and the
timing. `Auth` closes both.

The response channel is closed by collapsing both cases to the same
`Rejected` outcome, as above. A wrong password and an unknown email are
indistinguishable to the caller, so you cannot accidentally branch on the
difference and leak it back to the client.

The timing channel is the subtle one, and it is why the `stored: Option<…>`
matters. Argon2 is *deliberately slow*. If `Auth` did the obvious thing — return
early when `stored` is `None` — then an unknown email would answer in
microseconds and a known one in the tens-of-milliseconds an Argon2 verify takes.
That timing gap *is* the enumeration oracle. So on an unknown subject `Auth`
instead runs a full `Argon2Password::hash` — a **warmup** of equivalent cost —
and discards the result. A known subject runs `Argon2Password::verify`; an
unknown one runs the warmup; both perform exactly one Argon2 operation, so the
wall-clock time reveals nothing about whether the email exists. This is why you
pass the `Option` straight through rather than handling `None` yourself: the
constant-time-over-unknown-subjects property only holds because `Auth` owns that
branch.

## The challenge has a deadline

The MFA chapter noted that an `EmailCodeMechanism` challenge carries no lifetime
of its own — expiry is the orchestration layer's job. `Auth` is that layer.
`login_initiate` stamps the `LoginPending` with a `deadline` computed as `now +
challenge_ttl` using safe math (`checked_add`, saturating to the far future
rather than wrapping on overflow — the spine's safe-arithmetic discipline, no
bare `+`). `login_complete` compares the `now` you give it against that deadline
and rejects a late answer as `AuthError::Expired` before it even looks at the
code. A one-time code that never expired would be a standing replay target; the
deadline is what makes it genuinely one-shot in time as well as in use.

Because `Auth` takes `now` rather than reading a clock, the whole flow is
testable with a fixed `TrustedInstant`: advance the instant past the deadline and
assert `Expired`, all without a real clock or sleeping. That is the same time-
through-`T::Clock` discipline from [Trusted time](trusted-time.md), applied to
authentication.

## Failure is a typed error — but a rejected login is not a failure

This is the distinction to internalise. A wrong password or an unknown email is a
normal, expected *outcome* — `LoginOutcome::Rejected`, a value you match on — not
an `AuthError`. Keeping them out of the error type is what keeps them
indistinguishable. `AuthError` is reserved for the genuine faults of the flow
itself:

- `AuthError::Expired` — the code aged out past its deadline. The user waited too
  long; restart the login.
- `AuthError::MfaMismatch` — the second factor was wrong. The password already
  passed (you would not have a `LoginPending` otherwise), but the code did not.
- `AuthError::MfaUnavailable` — the possession factor could not do its job (for
  `EmailCodeMechanism`, an entropy-source failure while issuing). A system fault,
  not a user error.

`AuthError` is `#[non_exhaustive]`, implements `Display` and the standard
`Error` trait, and nothing in the crate panics on a policy path — the same GDPR
Art. 32 "typed errors, not panics" discipline the password and MFA chapters
applied, now at the flow level.

## What this is, and what comes later

This is the SCA login flow: compose knowledge and possession, challenge in
constant time, verify within a deadline, and return records the caller logs. It
serves PSD2 Art. 4(1)(a) (the SCA composition) and Art. 6 (independence and
non-leakage). The same `Auth` gate also carries ECSPR investor onboarding
(Reg. (EU) 2020/1503, Art. 21): an attributable, Auth-gated acknowledgement
over these existing primitives, with no new type — demonstrated as test-only
reuse in `tests/compliance_ecspr_onboarding.rs`. That is the "primitives
profile over frameworks" rule in action; the regulation → primitive → test
mapping lives in [`compliance.md`](../compliance.md).

The rationale — library-mediated and stateless, credential lookup as the
caller's, the constant-time unknown-subject warmup, the deadline, and why no
`PasswordVerifier` port was introduced (rule of three) — is recorded in
[ADR 0013](../adr/0013-auth-sca-flow.md). Where this flow sits against the PSD2
articles and the rest of the regulatory surface is in the regulation → primitive
→ test matrix in [`compliance.md`](../compliance.md) — that mapping lives there,
never duplicated into the guide.
