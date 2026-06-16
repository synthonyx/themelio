# A second factor

A password proves you know a secret. That is one factor, and on its own it is
not enough for a regulated service: a stolen or guessed password is the whole
breach. Strong customer authentication wants a *second*, independent factor — a
*possession* factor, something you *have* rather than something you *know*. The
canonical cheap one is a numeric code delivered out of band (to an email inbox,
an SMS, an authenticator app): you only have it if you control the channel it
was sent to.

`themelio-runtime`'s `mfa` module gives you that possession factor, behind the
facade's `mfa` feature:

```toml
[dependencies]
themelio = { version = "0.1", features = ["mfa"] }
```

This pairs with the knowledge factor from the [Hashing passwords](passwords.md)
chapter: a password *and* a possession factor together are the two independent
factors that strong customer authentication asks for. Stitching them into one
login flow is the next chapter, [Logging a user in](auth.md); here we cover the
possession factor in isolation, which is the piece you store and verify.

Like passwords, this is a runtime-tier crate, not a spine one — it reads OS
entropy to generate the code and pulls a hash implementation, both hosted
concerns. And like passwords, the secret crosses the API as the spine's
`Secret<Vec<u8>>` (see [The compliance vocabulary](compliance-vocabulary.md)),
so the code redacts itself in `Debug`, refuses to serialise, and is scrubbed
from memory on drop.

## A trait, with one mechanism behind it

Unlike `Argon2Password`, which is a single concrete type, MFA arrives as an
abstraction with one implementation behind it — the same shape as the audit
chain's `AuditLogger` port and its `FileAuditLogger` implementation.

- **`MfaMechanism`** is the trait: the possession-factor abstraction, agnostic
  to *how* the factor reaches the user. It is what the later authentication flow
  composes over, so a future SMS or authenticator-app mechanism slots in without
  the flow changing.
- **`EmailCodeMechanism`** is the one concrete mechanism today: a numeric code
  meant to be emailed. It pins BLAKE3 as its hash (the spine `Hasher` port's
  hosted default), exactly the way `FileAuditLogger` pins `Blake3` rather than
  staying generic.

The trait carries two operations — `issue` and `verify` — and two associated
types, a `Challenge` it persists and an `Error` it returns.

## Issue, then verify

The flow has two halves, separated in time by the round trip to the user.

```rust
use themelio::mfa::{EmailCodeMechanism, MfaMechanism};

let mechanism = EmailCodeMechanism::new(6); // a 6-digit code

// On challenge: mint a code. `issue` returns the secret to deliver and
// the challenge to persist.
let issued = mechanism.issue()?;
email_to_user(issued.secret);   // the Secret<Vec<u8>> code — send, never store
store_for_session(issued.challenge); // the EmailChallenge — persist, never the code

// On response: the user types the code back; verify it against what you stored.
let challenge = load_for_session();
let response: &[u8] = submitted_code_bytes();
mechanism.verify(&challenge, response)?; // Ok(()) on a match
```

`issue` returns an `Issued { secret, challenge }`. The two fields go to opposite
places, and keeping them straight is the whole point:

- `secret` is a `Secret<Vec<u8>>` — the plaintext code. You *deliver* it (email
  it to the user) and then let it drop. You never persist it and never log it;
  the `Secret` wrapper makes the wrong move awkward by refusing to serialise and
  redacting itself in `Debug`.
- `challenge` is the `EmailChallenge` you *persist* alongside the session. It is
  what `verify` reads back. It does not contain the code.

When the user submits their answer, `verify(&challenge, response)` returns
`Result<(), MfaError>` — `Ok(())` on a match, an error otherwise.

## Only the hash is stored, salted per challenge

The persisted `EmailChallenge` never holds the code. It holds a random salt and
`H(code ‖ salt)` — the BLAKE3 hash of the code concatenated with that salt.
This is the same discipline as a stored password: a dump of your challenge store
yields hashes, not codes, so it does not hand an attacker live second factors.

The salt is fresh and random for *every* challenge. That per-challenge salt is
dynamic linking: each stored hash is bound to the one challenge it belongs to,
so two challenges that happen to mint the same digits still store different
hashes, and a hash lifted from one challenge cannot be replayed against another.

The code is generated from OS randomness, zero-padded to the configured width by
construction — a leading-zero code like `004217` keeps its zeros, because each
position is generated as a decimal digit rather than the digits being read off
one large number. So a 6-digit mechanism always verifies a 6-character code.

## A fast hash here, a slow hash for passwords

The passwords chapter made a point of Argon2 being *deliberately slow* —
memory-hard, costly to compute, so that brute-forcing a stolen password hash is
infeasible. The MFA code uses plain BLAKE3, a *fast* hash, and that is the
correct choice, not a shortcut.

The two cases are different. A password is low-entropy, chosen by a human,
long-lived, and reused — a stolen hash is worth grinding offline for days, so
the hash must be expensive per guess. An emailed code is the opposite: it is
high-entropy for its size, machine-generated, **ephemeral** (it lives for one
short window), **single-use**, and **rate-limited** at the point of entry. There
is no long-lived offline grind to defend against, because the code is gone before
a grind could finish and an attacker only gets a handful of online attempts. A
slow hash would buy nothing and cost latency on every challenge. Match the hash
to the threat: slow for passwords, fast for ephemeral codes.

## Constant-time verify

`verify` compares the submitted response against the stored hash with a
constant-time equality check (`subtle::ConstantTimeEq`), never a short-circuiting
`==`. A naive comparison returns as soon as it finds the first mismatching byte,
and that timing difference leaks *how much* of the code was right — enough, over
many attempts, to recover it digit by digit. The constant-time compare takes the
same time whether the first byte is wrong or only the last, so verification time
reveals nothing about the code. This keeps the possession factor's verification
independent in the way SCA requires: a wrong answer leaks nothing usable.

## Failure is a typed error

`verify` returns `Result<(), MfaError>`, and like `PasswordError` the variants
carry the meaning:

- `Ok(())` — the response matches.
- `Err(MfaError::Mismatch)` — a wrong code. The *expected* failure on a bad
  attempt; an error you handle, not a `false` you might forget to check.
- `Err(MfaError::Rng)` — the OS entropy source failed while issuing a code. A
  system-level fault, distinct from a wrong answer.

`MfaError` is `#[non_exhaustive]`, implements `Display` and the standard `Error`
trait, and nothing in the crate panics on a policy path. A wrong code is a value
you match on, not an exception.

## What this is, and what comes later

This is the possession factor and only the possession factor: mint a code,
deliver it, verify the response in constant time against a salted hash. What it
deliberately leaves out is everything around it.

- **Delivery.** The crate produces the `Secret<Vec<u8>>` code; *sending* it (the
  actual email) is your service's job. The mechanism is named for email but knows
  nothing about SMTP.
- **Expiry / TTL.** The challenge has no lifetime baked in. Deciding a code is
  stale and refusing it is the orchestration layer's call.
- **Composing the factors.** Combining `verify_password` with a `MfaMechanism`
  into a single strong-customer-authentication flow — including the constant-time
  warmup that keeps an unknown subject indistinguishable from a known one — is
  `themelio-runtime`'s `auth` module, covered in [Logging a user in](auth.md). It composes over the
  `MfaMechanism` trait, which is exactly why the possession factor is a trait and
  not a concrete type.

The rationale — the trait/mechanism split, the fast-hash choice, the
per-challenge salt, the constant-time compare — is recorded in
[ADR 0012](../adr/0012-mfa-possession-factor.md). Where this primitive sits
against DORA Art. 9, NIS2 Art. 21(2)(j), PSD2 SCA Art. 4(1)(b)/5/6, and the
ENISA guideline is in the regulation → primitive → test matrix in
[`compliance.md`](../compliance.md) — that mapping lives there, never duplicated
into the guide.
```
