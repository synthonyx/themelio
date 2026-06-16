//! Themelio runtime-tier password hashing.
//!
//! [`Argon2Password`](crate::password::Argon2Password) is the authentication **knowledge factor** — Argon2id
//! (version 0x13 / v19) with the library-default cost parameters (ADR 0011). It
//! is a *concrete* runtime type, not a spine port (rule of three: a swappable
//! `Password` port waits for a second hasher). Plaintext crosses the API as the
//! spine's [`Secret`](themelio_foundation::secret::Secret) (zeroized on drop, never logged or serialised), and every
//! failure is a typed [`PasswordError`](crate::password::PasswordError) — nothing panics (GDPR Art. 32).

use core::fmt;

use argon2::Argon2;
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use themelio_foundation::secret::Secret;

/// An Argon2id (v19) password hasher with the library-default cost parameters.
#[derive(Debug, Clone, Copy, Default)]
pub struct Argon2Password;

impl Argon2Password {
    /// A hasher using the Argon2id v19 library-default cost parameters.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Hash `password` with a fresh random salt, returning the PHC-encoded hash
    /// (`$argon2id$v=19$…`) to store. The plaintext is never logged or
    /// serialised.
    ///
    /// # Errors
    /// [`PasswordError::Hashing`] if the underlying hasher rejects the input.
    pub fn hash(&self, password: &Secret<Vec<u8>>) -> Result<String, PasswordError> {
        let salt = SaltString::generate(&mut OsRng);
        let hash = Argon2::default()
            .hash_password(password.expose_secret().as_slice(), &salt)
            .map_err(|_| PasswordError::Hashing)?;
        Ok(hash.to_string())
    }

    /// Verify `password` against a stored PHC `hash`.
    ///
    /// # Errors
    /// [`PasswordError::Mismatch`] if the password does not match;
    /// [`PasswordError::Malformed`] if the stored hash cannot be parsed. Never
    /// panics.
    pub fn verify(&self, password: &Secret<Vec<u8>>, hash: &str) -> Result<(), PasswordError> {
        let parsed = PasswordHash::new(hash).map_err(|_| PasswordError::Malformed)?;
        match Argon2::default().verify_password(password.expose_secret().as_slice(), &parsed) {
            Ok(()) => Ok(()),
            Err(argon2::password_hash::Error::Password) => Err(PasswordError::Mismatch),
            Err(_) => Err(PasswordError::Malformed),
        }
    }
}

/// Why a password operation failed (GDPR Art. 32 — typed errors, never panics).
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PasswordError {
    /// The password did not match the stored hash.
    Mismatch,
    /// The stored hash string is not a valid PHC Argon2 hash.
    Malformed,
    /// Hashing failed (e.g. invalid parameters).
    Hashing,
}

impl fmt::Display for PasswordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PasswordError::Mismatch => f.write_str("password does not match"),
            PasswordError::Malformed => f.write_str("stored password hash is malformed"),
            PasswordError::Hashing => f.write_str("password hashing failed"),
        }
    }
}

impl core::error::Error for PasswordError {}
