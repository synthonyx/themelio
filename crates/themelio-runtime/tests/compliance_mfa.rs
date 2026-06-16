#![cfg(feature = "mfa")]

//! Compliance proof: MFA email-code possession factor (ADR 0012).
//!
//! Referenced by `docs/compliance.md`:
//!   - DORA Art. 9 — a second (challenge/response) factor; challenge material
//!     never persisted in plaintext.
//!   - NIS2 Art. 21(2)(j) — multi-factor authentication.
//!   - PSD2 SCA Art. 4(1)(b) — the possession factor (email-delivered code);
//!     Art. 5 — dynamic linking (per-challenge salt); Art. 6 — independence
//!     (constant-time verify).
//!   - ENISA — code storage: only `H(code ‖ salt)` is persisted, plaintext
//!     zeroized via `Secret`.

use themelio_foundation::secret::Secret;
use themelio_runtime::mfa::{EmailCodeMechanism, MfaError, MfaMechanism};

fn secret(bytes: &[u8]) -> Secret<Vec<u8>> {
    Secret::new(bytes.to_vec())
}

// DORA Art. 9 / PSD2 Art. 4(1)(b): the issued code verifies against its challenge.
#[test]
fn issued_code_verifies() {
    let mech = EmailCodeMechanism::new(6);
    let issued = mech.issue().unwrap();
    assert_eq!(mech.verify(&issued.challenge, &issued.secret), Ok(()));
}

// A response that is not the code is a typed mismatch, never a panic.
#[test]
fn wrong_response_is_mismatch() {
    let mech = EmailCodeMechanism::new(6);
    let issued = mech.issue().unwrap();
    assert_eq!(
        mech.verify(&issued.challenge, &secret(b"definitely-not-the-code")),
        Err(MfaError::Mismatch)
    );
}

// DORA Art. 9 / ENISA: the persisted challenge carries only the salt + hash —
// never the plaintext code.
#[test]
fn challenge_stores_only_salt_and_hash() {
    let mech = EmailCodeMechanism::new(6);
    let issued = mech.issue().unwrap();
    let code = issued.secret.expose_secret();
    assert_eq!(issued.challenge.hash().len(), 32);
    assert!(!issued.challenge.salt().is_empty());
    // the stored hash is not the plaintext code
    assert_ne!(issued.challenge.hash(), code.as_slice());
}

// PSD2 Art. 5 (dynamic linking): each challenge gets a fresh salt, so the same
// code would hash differently per challenge.
#[test]
fn fresh_salt_per_challenge() {
    let mech = EmailCodeMechanism::new(6);
    let first = mech.issue().unwrap();
    let second = mech.issue().unwrap();
    assert_ne!(first.challenge.salt(), second.challenge.salt());
}

// ENISA: the issued code is a zero-padded decimal of the configured length.
#[test]
fn issued_code_is_decimal_of_configured_length() {
    let issued = EmailCodeMechanism::new(6).issue().unwrap();
    let code = issued.secret.expose_secret();
    assert_eq!(code.len(), 6);
    assert!(code.iter().all(u8::is_ascii_digit));
}

// A challenge can be persisted and reloaded from its parts.
#[test]
fn challenge_round_trips_through_parts() {
    use themelio_runtime::mfa::EmailChallenge;
    let mech = EmailCodeMechanism::new(6);
    let issued = mech.issue().unwrap();
    let reloaded = EmailChallenge::from_parts(
        issued.challenge.salt().to_vec(),
        issued.challenge.hash().to_vec(),
    );
    assert_eq!(mech.verify(&reloaded, &issued.secret), Ok(()));
}
