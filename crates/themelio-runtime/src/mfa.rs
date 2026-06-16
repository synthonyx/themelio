//! Themelio runtime-tier multi-factor authentication — the possession factor.
//!
//! [`MfaMechanism`](crate::mfa::MfaMechanism) is the possession-factor abstraction the later auth flow
//! composes over; [`EmailCodeMechanism`](crate::mfa::EmailCodeMechanism) is the one concrete mechanism — an
//! email-delivered numeric code (ADR 0012), mirroring the
//! `AuditLogger`/`FileAuditLogger` split.
//!
//! The code is generated from OS randomness, only its salted hash
//! `H(code ‖ salt)` is persisted (the plaintext is a [`Secret`](themelio_foundation::secret::Secret), zeroized on
//! drop and never stored or logged), and verification is constant-time
//! ([`subtle::ConstantTimeEq`]) so it leaks no information about how much of the
//! code matched. A fresh per-challenge salt provides PSD2 dynamic linking.

use crate::audit::Blake3;
use subtle::ConstantTimeEq;
use themelio_foundation::audit::Hasher;
use themelio_foundation::secret::Secret;

/// The number of OS-random bytes drawn per salt.
const SALT_LEN: usize = 16;
/// The largest multiple of 10 that fits in a `u8` domain (`25 * 10`); bytes at
/// or above it are rejected so the digit mapping stays unbiased.
const DIGIT_REJECT_THRESHOLD: u8 = 250;

/// A freshly issued possession-factor challenge: the secret to deliver to the
/// user, and the [`Challenge`](MfaMechanism::Challenge) to persist.
pub struct Issued<C> {
    /// The secret to deliver out-of-band (e.g. email the code to the user).
    pub secret: Secret<Vec<u8>>,
    /// The challenge to persist for later [`verify`](MfaMechanism::verify).
    pub challenge: C,
}

/// A possession factor: issue a challenge, then verify a response against it.
///
/// The persisted [`Challenge`](MfaMechanism::Challenge) never carries the
/// plaintext — only what is needed to check a later response.
///
/// This models a **server-issued challenge/response** factor over a shared
/// secret (email/SMS code): `issue` mints a fresh secret and verification
/// compares a submitted byte-string. Asymmetric factors (WebAuthn) or
/// standing-secret factors (TOTP) have a different lifecycle and would warrant
/// their own abstraction rather than being forced through this one.
pub trait MfaMechanism {
    /// The material persisted between `issue` and `verify` (e.g. a salt + hash).
    type Challenge;
    /// Why an operation failed.
    type Error;

    /// Issue a fresh challenge ([`Issued`]): the secret to deliver to the user
    /// (e.g. email) and the [`Challenge`](MfaMechanism::Challenge) to persist.
    ///
    /// # Errors
    /// Implementation-defined (e.g. an OS-entropy failure).
    fn issue(&self) -> Result<Issued<Self::Challenge>, Self::Error>;

    /// Verify `response` against a persisted `challenge`, in constant time.
    ///
    /// # Errors
    /// A non-matching response, or an implementation-defined failure.
    fn verify(
        &self,
        challenge: &Self::Challenge,
        response: &Secret<Vec<u8>>,
    ) -> Result<(), Self::Error>;
}

/// What an [`EmailCodeMechanism`] persists: the per-challenge salt and the
/// salted hash of the code. Carries no plaintext, so it is safe to store.
///
/// The hash is exposed width-agnostically (`&[u8]`), so the persisted format is
/// not pinned to a particular digest size even though the current mechanism
/// uses `Blake3` — mirroring the spine `Hasher` port's hash-agility (ADR 0003).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EmailChallenge {
    salt: Vec<u8>,
    hash: Vec<u8>,
}

impl EmailChallenge {
    /// Reconstruct a challenge from its persisted parts (salt, code hash).
    #[must_use]
    pub fn from_parts(salt: Vec<u8>, hash: Vec<u8>) -> Self {
        Self { salt, hash }
    }

    /// The per-challenge salt.
    #[must_use]
    pub fn salt(&self) -> &[u8] {
        &self.salt
    }

    /// The stored salted hash `H(code ‖ salt)`.
    #[must_use]
    pub fn hash(&self) -> &[u8] {
        &self.hash
    }
}

/// An email-delivered numeric-code possession factor (ADR 0012).
///
/// Issues a zero-padded decimal code of the configured length and stores only
/// its `Blake3` salted hash. Verification is constant-time.
#[derive(Debug, Clone, Copy)]
pub struct EmailCodeMechanism {
    digits: usize,
}

impl EmailCodeMechanism {
    /// A mechanism issuing codes of `digits` decimal digits. `digits` is clamped
    /// to the supported `4..=9` range, so a degenerate (e.g. empty) code can
    /// never be issued.
    #[must_use]
    pub fn new(digits: usize) -> Self {
        Self {
            digits: digits.clamp(4, 9),
        }
    }
}

/// `H(code ‖ salt)` under the hosted-default [`Blake3`] hasher.
fn hash_code(code: &[u8], salt: &[u8]) -> [u8; 32] {
    let mut input = code.to_vec();
    input.extend_from_slice(salt);
    Blake3::hash(&input)
}

/// Fill `buf` with OS randomness.
fn fill_random(buf: &mut [u8]) -> Result<(), MfaError> {
    getrandom::getrandom(buf).map_err(|_| MfaError::Rng)
}

impl MfaMechanism for EmailCodeMechanism {
    type Challenge = EmailChallenge;
    type Error = MfaError;

    fn issue(&self) -> Result<Issued<EmailChallenge>, MfaError> {
        // A zero-padded decimal code: each position is a digit, so leading
        // zeros are preserved. Rejection sampling keeps the mapping unbiased;
        // `wrapping_div`/`wrapping_add` keep it free of bare arithmetic.
        let mut code = Vec::with_capacity(self.digits);
        let mut scratch = [0_u8; 32];
        while code.len() < self.digits {
            fill_random(&mut scratch)?;
            for &byte in &scratch {
                if code.len() >= self.digits {
                    break;
                }
                if byte < DIGIT_REJECT_THRESHOLD {
                    let digit = byte.wrapping_div(25); // 0..=9, uniform
                    code.push(b'0'.wrapping_add(digit));
                }
            }
        }

        let mut salt = vec![0_u8; SALT_LEN];
        fill_random(&mut salt)?;
        let hash = hash_code(&code, &salt).to_vec();

        Ok(Issued {
            secret: Secret::new(code),
            challenge: EmailChallenge { salt, hash },
        })
    }

    fn verify(
        &self,
        challenge: &EmailChallenge,
        response: &Secret<Vec<u8>>,
    ) -> Result<(), MfaError> {
        let computed = hash_code(response.expose_secret(), &challenge.salt);
        if bool::from(computed.as_slice().ct_eq(&challenge.hash)) {
            Ok(())
        } else {
            Err(MfaError::Mismatch)
        }
    }
}

/// Why a multi-factor operation failed (typed; never panics).
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MfaError {
    /// The response did not match the challenge.
    Mismatch,
    /// The OS entropy source failed.
    Rng,
}

impl core::fmt::Display for MfaError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            MfaError::Mismatch => f.write_str("MFA response does not match"),
            MfaError::Rng => f.write_str("OS entropy source failed"),
        }
    }
}

impl core::error::Error for MfaError {}
