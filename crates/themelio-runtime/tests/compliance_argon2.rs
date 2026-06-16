#![cfg(feature = "password")]

//! Compliance proof: Argon2id password hashing (ADR 0011).
//!
//! Referenced by `docs/compliance.md`:
//!   - GDPR Art. 32 — password hashing, and typed errors (never panics) on verify.
//!   - DORA Art. 9 — the authentication password factor.
//!   - ISO 27001 A.8.5 — secure authentication information.
//!   - ENISA crypto guideline — Argon2id v19 with library defaults.

use themelio_foundation::secret::Secret;
use themelio_runtime::password::{Argon2Password, PasswordError};

fn secret(bytes: &[u8]) -> Secret<Vec<u8>> {
    Secret::new(bytes.to_vec())
}

// GDPR Art. 32 / DORA Art. 9 / ISO A.8.5: a hashed password verifies.
#[test]
fn hash_then_verify_round_trip() {
    let hasher = Argon2Password::new();
    let hash = hasher
        .hash(&secret(b"correct horse battery staple"))
        .unwrap();
    assert_eq!(
        hasher.verify(&secret(b"correct horse battery staple"), &hash),
        Ok(())
    );
}

// GDPR Art. 32: a wrong password is a typed error, not a panic and not a silent pass.
#[test]
fn wrong_password_is_a_typed_mismatch() {
    let hasher = Argon2Password::new();
    let hash = hasher.hash(&secret(b"right")).unwrap();
    assert_eq!(
        hasher.verify(&secret(b"wrong"), &hash),
        Err(PasswordError::Mismatch)
    );
}

// GDPR Art. 32: a malformed stored hash is a typed error, not a panic.
#[test]
fn malformed_stored_hash_is_a_typed_error() {
    let hasher = Argon2Password::new();
    assert_eq!(
        hasher.verify(&secret(b"whatever"), "not-a-phc-hash"),
        Err(PasswordError::Malformed)
    );
}

// ENISA: the stored hash is PHC-encoded Argon2id, version 19.
#[test]
fn hash_is_argon2id_v19_phc() {
    let hash = Argon2Password::new().hash(&secret(b"pw")).unwrap();
    assert!(hash.starts_with("$argon2id$v=19$"), "got: {hash}");
}

// A fresh random salt per call: the same password hashes to different strings,
// yet each still verifies.
#[test]
fn salt_is_random_per_hash() {
    let hasher = Argon2Password::new();
    let first = hasher.hash(&secret(b"same")).unwrap();
    let second = hasher.hash(&secret(b"same")).unwrap();
    assert_ne!(first, second);
    assert_eq!(hasher.verify(&secret(b"same"), &first), Ok(()));
    assert_eq!(hasher.verify(&secret(b"same"), &second), Ok(()));
}
