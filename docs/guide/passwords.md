# Hashing passwords

A password is a *knowledge factor*: the thing a user knows that proves they are
who they claim to be. Storing one safely is the first authentication building
block a regulated service needs, and it is a problem with exactly one right
answer — never keep the plaintext, store a slow, salted hash, and compare in
constant time. `themelio-runtime`'s `password` module gives you that answer as a
single concrete type, `Argon2Password`, behind the facade's `password` feature:

```toml
[dependencies]
themelio = { version = "0.1", features = ["password"] }
```

Unlike most of what the guide has covered so far, this lives in the runtime
tier, not the spine. Password hashing pulls a heavy dependency and reads OS
entropy for its salt — both hosted concerns — so it has no business in the
`no_std` spine. What *does* come from the spine is the way the plaintext is
carried: as a `Secret<Vec<u8>>` (see [The compliance
vocabulary](compliance-vocabulary.md)), so the credential redacts itself,
refuses to serialise, and is scrubbed from memory on drop.

## Storing and checking a password

The whole surface is three calls:

```rust
use themelio::password::{Argon2Password, PasswordError};
use themelio::foundation::secret::Secret;

let hasher = Argon2Password::new();

// On signup: hash the plaintext, store the returned string.
let plaintext = Secret::new(b"correct horse battery staple".to_vec());
let stored: String = hasher.hash(&plaintext)?;
// stored is a PHC string: "$argon2id$v=19$m=...,t=...,p=...$<salt>$<hash>"

// On login: verify a fresh attempt against the stored string.
let attempt = Secret::new(b"correct horse battery staple".to_vec());
hasher.verify(&attempt, &stored)?;   // Ok(()) on a match
```

`hash` returns a [PHC string](https://github.com/P-H-C/phc-string-format) — the
`$argon2id$v=19$…` format that carries the algorithm, the cost parameters, the
per-hash salt, and the digest all in one self-describing line. That single
string is the only thing you persist. There is no separate salt column to
manage: the salt is OS-random and generated fresh for every `hash`, so two
identical passwords produce two different stored strings, and it travels inside
the PHC string for `verify` to read back.

The algorithm is Argon2id (version 19), the memory-hard password hash that is
the current consensus choice, run with the library's OWASP-aligned default cost
parameters. `verify` is constant-time, so a wrong guess takes the same time to
reject as a near-miss — an attacker learns nothing from timing.

## The plaintext is a `Secret<Vec<u8>>`, not a `String`

Both `hash` and `verify` take `&Secret<Vec<u8>>`, never a bare `String` or
`&[u8]`. This is deliberate, and it is the same `Secret<T>` from the spine's
compliance vocabulary doing its job here. Wrapping the plaintext means it cannot
accidentally land in a log line or a `Debug` dump (it prints `Secret(<redacted>)`),
it cannot be serialised onto the wire or into a store (`Secret` has no
`Serialize`, even with the `serde` feature on), and it is zeroed out of memory
when the `Secret` is dropped. The crate itself never logs or serialises what you
hand it.

It is `Vec<u8>`, not `String`, for a concrete spine reason: the spine's
`Zeroize` port can scrub a `Vec<u8>` in safe code but cannot scrub a `String`
(it exposes no safe `&mut [u8]`), so there is no `Secret<String>` to reach for.
Take the password's bytes — `password.into_bytes()` on the `String` you receive
at your edge — and wrap those.

## Failure is a typed error, not a panic and not a bool

`verify` returns `Result<(), PasswordError>`, and the variants matter:

- `Ok(())` — the attempt matches the stored hash.
- `Err(PasswordError::Mismatch)` — a wrong password. This is the *expected*
  failure on a bad login; it is an error you handle, not an exception and not a
  `false` you might forget to check.
- `Err(PasswordError::Malformed)` — the stored string is not a valid hash (a
  corrupted or truncated record). Distinct from a wrong password, because it
  means something is wrong with your *storage*, not with the user's input.

`PasswordError` is `#[non_exhaustive]`, implements `Display` and the standard
`Error` trait, and the upstream `argon2` error type never surfaces through it.
Nothing in the crate panics on a policy path — a wrong password, a garbage
stored hash, a hashing failure are all values you can match on. That is GDPR
Art. 32's "typed errors, not panics" discipline applied to authentication: the
security-relevant outcome is in the type, so you cannot ignore it by accident.

A login check, then, reads:

```rust
match hasher.verify(&attempt, &stored) {
    Ok(())                          => grant_session(),
    Err(PasswordError::Mismatch)    => reject_login(),       // expected: bad password
    Err(PasswordError::Malformed)   => alert_corrupt_record(), // a storage problem
    Err(e)                          => log_and_fail(e),      // non_exhaustive: catch the rest
}
```

## A concrete type, not a port — for now

Everywhere else the guide has shown a spine *port* with a runtime *implementation*
behind it — `Clock` / `SystemClock`, `Hasher` / `Blake3`. `Argon2Password` is
not that. It is a concrete type with no port behind it, exactly as
`SystemClock` is the one concrete `Clock` impl rather than a trait of its own.
Themelio promotes a swappable seam only at the second real implementation (the
rule of three in `CLAUDE.md`), and there is one password hasher, so there is no
`PasswordHasher` trait to choose between yet. If a second algorithm ever earns
its place, the port arrives then; until it does, you depend on the concrete type
directly. The decision is recorded in
[ADR 0011](../adr/0011-password-hashing-argon2id.md).

## What this is, and what comes later

This is the knowledge factor and only the knowledge factor: prove you know the
password. The *possession* factor (something you have — a hardware key, a TOTP
code) and the orchestration of a full strong-customer-authentication flow that
combines them are sibling `themelio-runtime` modules that build on this one: [A second
factor](mfa.md) (the `mfa` module) and [Logging a user in](auth.md)
(the `auth` module). `Argon2Password` covers storing and checking a password
correctly, which is the foundation the rest of authentication stands on.

Where this primitive sits against GDPR Art. 32, DORA Art. 9, ISO 27001 A.8.5,
and the ENISA crypto guideline is recorded in the regulation → primitive → test
matrix in [`compliance.md`](../compliance.md) — that mapping lives there, never
duplicated into the guide.
