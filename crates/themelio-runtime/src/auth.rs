//! Themelio runtime-tier PSD2 Strong Customer Authentication login flow.
//!
//! [`Auth`](crate::auth::Auth) composes the knowledge factor ([`Argon2Password`](crate::password::Argon2Password)) and a possession
//! factor (any [`MfaMechanism`](crate::mfa::MfaMechanism)) into one two-call login flow (ADR 0013):
//! [`login_initiate`](crate::auth::Auth::login_initiate) checks the password and issues an
//! MFA challenge, [`login_complete`](crate::auth::Auth::login_complete) verifies the
//! response. It is **library-mediated and stateless** — it takes `now` and
//! *returns* the [`AuditRecord`](themelio_foundation::audit::AuditRecord)s for the caller to log, the caller persists the
//! [`LoginPending`](crate::auth::LoginPending) between the two calls, and the caller looks up credentials.
//!
//! The unknown-subject path is **constant-time** (PSD2 Art. 6): a missing email
//! runs an equivalent-cost Argon2 warmup, so login timing cannot enumerate which
//! emails are registered, and yields the same [`Rejected`](crate::auth::LoginOutcome::Rejected)
//! outcome as a wrong password.

use core::time::Duration;

use crate::mfa::MfaMechanism;
use crate::password::Argon2Password;
use themelio_foundation::audit::AuditRecord;
use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_foundation::secret::Secret;
use themelio_foundation::time::{TrustedInstant, WallClock};

/// A subject's stored credential, as looked up by the caller and handed to
/// [`Auth::login_initiate`] for a known subject. `Auth` never stores or queries
/// these — credential storage is product policy.
#[derive(Debug, Clone)]
pub struct StoredCredential {
    /// The principal this credential authenticates.
    pub subject: PrincipalId,
    /// The PHC-encoded password hash (from [`Argon2Password::hash`]).
    pub password_hash: String,
}

/// The pending state between [`Auth::login_initiate`] and
/// [`Auth::login_complete`]: the resolved subject, the MFA challenge to verify,
/// and the deadline by which the response must arrive. The caller persists it.
#[derive(Debug, Clone)]
pub struct LoginPending<C> {
    subject: PrincipalId,
    challenge: C,
    deadline: WallClock,
}

impl<C> LoginPending<C> {
    /// Reconstruct a pending login from its persisted parts — so a stateless
    /// service can store it between `login_initiate` and `login_complete` (which
    /// may land on different instances) and reload it. The `deadline` is a
    /// [`WallClock`]; the `challenge` is whatever the mechanism persists (e.g.
    /// [`EmailChallenge`](crate::mfa::EmailChallenge) via its own `from_parts`).
    #[must_use]
    pub fn from_parts(subject: PrincipalId, challenge: C, deadline: WallClock) -> Self {
        Self {
            subject,
            challenge,
            deadline,
        }
    }

    /// The subject this pending login authenticates.
    #[must_use]
    pub fn subject(&self) -> &PrincipalId {
        &self.subject
    }

    /// The MFA challenge to verify the response against.
    #[must_use]
    pub fn challenge(&self) -> &C {
        &self.challenge
    }

    /// The wall-clock deadline by which the response must arrive.
    #[must_use]
    pub fn deadline(&self) -> WallClock {
        self.deadline
    }
}

/// The result of [`Auth::login_initiate`].
#[non_exhaustive]
pub enum LoginOutcome<C> {
    /// The password matched: deliver `code` to the subject (e.g. by email) and
    /// persist `pending` for [`Auth::login_complete`].
    Challenged {
        /// The resolved subject.
        subject: PrincipalId,
        /// The one-time code to deliver out-of-band.
        code: Secret<Vec<u8>>,
        /// The state to persist until the response arrives.
        pending: LoginPending<C>,
    },
    /// The first factor failed — a wrong password or an unknown subject,
    /// deliberately indistinguishable (no user enumeration).
    Rejected,
}

/// A completed authentication.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Authenticated {
    /// The authenticated subject.
    pub subject: PrincipalId,
}

/// Why a login step failed. A wrong password / unknown subject is **not** an
/// error — it is [`LoginOutcome::Rejected`]; these are the system and timeliness
/// failures.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AuthError {
    /// The MFA challenge expired before the response arrived.
    Expired,
    /// The MFA response did not match the challenge.
    MfaMismatch,
    /// The MFA mechanism could not issue a challenge (e.g. an entropy failure).
    MfaUnavailable,
}

impl core::fmt::Display for AuthError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            AuthError::Expired => f.write_str("the authentication challenge expired"),
            AuthError::MfaMismatch => f.write_str("the second-factor response did not match"),
            AuthError::MfaUnavailable => f.write_str("could not issue a second-factor challenge"),
        }
    }
}

impl core::error::Error for AuthError {}

/// The PSD2 SCA login orchestrator: a knowledge factor ([`Argon2Password`]) and
/// a possession factor (`M`) composed into one flow (ADR 0013).
pub struct Auth<M: MfaMechanism> {
    password: Argon2Password,
    mfa: M,
    challenge_ttl: Duration,
}

impl<M: MfaMechanism> Auth<M> {
    /// An `Auth` issuing MFA challenges valid for `challenge_ttl`.
    #[must_use]
    pub fn new(mfa: M, challenge_ttl: Duration) -> Self {
        Self {
            password: Argon2Password::new(),
            mfa,
            challenge_ttl,
        }
    }

    /// Begin a login: verify the password (knowledge factor) and, on success,
    /// issue an MFA challenge (possession factor). Returns the outcome plus the
    /// `login_initiate` [`AuditRecord`] to log — attributed to the claimed
    /// `email`, recorded for every attempt.
    ///
    /// The unknown-subject path runs an equivalent-cost Argon2 warmup so timing
    /// cannot enumerate registered emails (PSD2 Art. 6).
    ///
    /// # Errors
    /// [`AuthError::MfaUnavailable`] if the MFA mechanism cannot issue.
    pub fn login_initiate(
        &self,
        now: TrustedInstant,
        correlation: CorrelationId,
        email: &str,
        password: &Secret<Vec<u8>>,
        stored: Option<StoredCredential>,
    ) -> (Result<LoginOutcome<M::Challenge>, AuthError>, AuditRecord) {
        let record = AuditRecord::new(
            now,
            OriginSnapshot::Principal(PrincipalId::new(email)),
            correlation,
            "login_initiate",
        );

        let outcome = match stored {
            Some(credential)
                if self
                    .password
                    .verify(password, &credential.password_hash)
                    .is_ok() =>
            {
                match self.mfa.issue() {
                    Ok(issued) => Ok(LoginOutcome::Challenged {
                        subject: credential.subject.clone(),
                        code: issued.secret,
                        pending: LoginPending {
                            subject: credential.subject,
                            challenge: issued.challenge,
                            deadline: deadline_after(now, self.challenge_ttl),
                        },
                    }),
                    Err(_) => Err(AuthError::MfaUnavailable),
                }
            }
            Some(_) => Ok(LoginOutcome::Rejected),
            None => {
                // Unknown subject: run an equivalent-cost warmup so the timing
                // matches the wrong-password path (PSD2 Art. 6).
                let _ = self.password.hash(password);
                Ok(LoginOutcome::Rejected)
            }
        };

        (outcome, record)
    }

    /// Complete a login: check the challenge has not expired, then verify the
    /// MFA `response`. Returns the result plus the `login_complete`
    /// [`AuditRecord`] to log — attributed to the resolved subject.
    ///
    /// # Errors
    /// [`AuthError::Expired`] if `now` is past the challenge deadline;
    /// [`AuthError::MfaMismatch`] if the response does not match.
    pub fn login_complete(
        &self,
        now: TrustedInstant,
        correlation: CorrelationId,
        pending: &LoginPending<M::Challenge>,
        response: &Secret<Vec<u8>>,
    ) -> (Result<Authenticated, AuthError>, AuditRecord) {
        let record = AuditRecord::new(
            now,
            OriginSnapshot::Principal(pending.subject.clone()),
            correlation,
            "login_complete",
        );

        let result = if now.wall_clock.as_nanos() > pending.deadline.as_nanos() {
            Err(AuthError::Expired)
        } else {
            match self.mfa.verify(&pending.challenge, response) {
                Ok(()) => Ok(Authenticated {
                    subject: pending.subject.clone(),
                }),
                Err(_) => Err(AuthError::MfaMismatch),
            }
        };

        (result, record)
    }
}

/// The wall-clock cutoff `now + ttl`, saturating to the far future on overflow
/// (safe math — no bare arithmetic).
fn deadline_after(now: TrustedInstant, ttl: Duration) -> WallClock {
    let ttl_nanos = i128::try_from(ttl.as_nanos()).unwrap_or(i128::MAX);
    let deadline = now
        .wall_clock
        .as_nanos()
        .checked_add(ttl_nanos)
        .unwrap_or(i128::MAX);
    WallClock::from_nanos(deadline)
}
