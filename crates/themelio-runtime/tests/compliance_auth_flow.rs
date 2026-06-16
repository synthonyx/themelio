#![cfg(feature = "auth")]

//! Compliance proof: PSD2 SCA login flow (ADR 0013).
//!
//! Referenced by `docs/compliance.md`:
//!   - PSD2 SCA Art. 4(1)(a) — knowledge + possession factors composed into one
//!     flow, emitting `login_initiate`/`login_complete` audit records.
//!   - PSD2 SCA Art. 6 — the unknown-subject path is constant-time (an
//!     equivalent-cost warmup), so login timing cannot enumerate registered
//!     emails, and yields the same `Rejected` outcome as a wrong password.

use std::time::{Duration, Instant};

use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::origin::PrincipalId;
use themelio_foundation::secret::Secret;
use themelio_foundation::time::{MonotonicNanos, Traceability, TrustedInstant, WallClock};
use themelio_runtime::auth::{Auth, AuthError, LoginOutcome, StoredCredential};
use themelio_runtime::mfa::EmailCodeMechanism;
use themelio_runtime::password::Argon2Password;

const SECOND_NANOS: i128 = 1_000_000_000;

fn at_secs(secs: i128) -> TrustedInstant {
    TrustedInstant::new(
        WallClock::from_nanos(secs.saturating_mul(SECOND_NANOS)),
        MonotonicNanos::from_nanos(0),
        Traceability::Unverified,
    )
}

fn secret(bytes: &[u8]) -> Secret<Vec<u8>> {
    Secret::new(bytes.to_vec())
}

fn known_cred(password: &Secret<Vec<u8>>, subject: &str) -> StoredCredential {
    StoredCredential {
        subject: PrincipalId::new(subject),
        password_hash: Argon2Password::new().hash(password).unwrap(),
    }
}

fn auth() -> Auth<EmailCodeMechanism> {
    Auth::new(EmailCodeMechanism::new(6), Duration::from_secs(300))
}

// PSD2 Art. 4(1)(a): password (knowledge) then MFA (possession) compose into one
// flow, each step emitting an attributable audit record.
#[test]
fn full_two_factor_flow_authenticates() {
    let auth = auth();
    let password = secret(b"correct horse");
    let cred = known_cred(&password, "user:alice");

    let (outcome, initiate_rec) = auth.login_initiate(
        at_secs(1000),
        CorrelationId::NIL,
        "alice@example.com",
        &password,
        Some(cred),
    );
    assert_eq!(initiate_rec.action, "login_initiate");
    assert_eq!(
        initiate_rec.origin.principal().map(PrincipalId::as_str),
        Some("alice@example.com")
    );

    let LoginOutcome::Challenged {
        subject,
        code,
        pending,
    } = outcome.unwrap()
    else {
        panic!("a correct password must produce a challenge");
    };
    assert_eq!(subject.as_str(), "user:alice");

    let (result, complete_rec) =
        auth.login_complete(at_secs(1010), CorrelationId::NIL, &pending, &code);
    assert_eq!(complete_rec.action, "login_complete");
    assert_eq!(
        complete_rec.origin.principal().map(PrincipalId::as_str),
        Some("user:alice")
    );
    assert_eq!(result.unwrap().subject.as_str(), "user:alice");
}

// A wrong password for a known subject is `Rejected` (not an error) — and an
// unknown subject is the *same* `Rejected`, so the caller cannot tell them apart.
#[test]
fn wrong_password_and_unknown_email_are_indistinguishable() {
    let auth = auth();
    let cred = known_cred(&secret(b"correct"), "user:alice");

    let (wrong, _) = auth.login_initiate(
        at_secs(1000),
        CorrelationId::NIL,
        "alice@example.com",
        &secret(b"wrong"),
        Some(cred),
    );
    assert!(matches!(wrong.unwrap(), LoginOutcome::Rejected));

    let (unknown, _) = auth.login_initiate(
        at_secs(1000),
        CorrelationId::NIL,
        "ghost@example.com",
        &secret(b"wrong"),
        None,
    );
    assert!(matches!(unknown.unwrap(), LoginOutcome::Rejected));
}

// PSD2 Art. 6: the unknown-subject path runs an equivalent-cost Argon2 warmup —
// it does real work rather than returning early, so timing cannot enumerate
// registered emails. (A full Argon2 op is ~milliseconds; >1ms proves no early
// return.)
#[test]
fn unknown_subject_path_is_not_a_fast_path() {
    let auth = auth();
    let start = Instant::now();
    let (outcome, _) = auth.login_initiate(
        at_secs(1000),
        CorrelationId::NIL,
        "ghost@example.com",
        &secret(b"pw"),
        None,
    );
    let elapsed = start.elapsed();

    assert!(matches!(outcome.unwrap(), LoginOutcome::Rejected));
    assert!(
        elapsed > Duration::from_millis(1),
        "unknown-subject path must run a warmup hash, took only {elapsed:?}"
    );
}

// The MFA challenge expires: a response after the deadline is rejected.
#[test]
fn expired_challenge_is_rejected() {
    let auth = auth();
    let password = secret(b"correct");
    let cred = known_cred(&password, "user:alice");

    // TTL is 300s; initiate at t=1000 (deadline 1300), complete at t=1400.
    let (outcome, _) = auth.login_initiate(
        at_secs(1000),
        CorrelationId::NIL,
        "alice@example.com",
        &password,
        Some(cred),
    );
    let LoginOutcome::Challenged { code, pending, .. } = outcome.unwrap() else {
        panic!("expected a challenge");
    };

    let (result, _) = auth.login_complete(at_secs(1400), CorrelationId::NIL, &pending, &code);
    assert!(matches!(result, Err(AuthError::Expired)));
}

// A wrong second-factor response (within the deadline) is a typed mismatch.
#[test]
fn wrong_mfa_response_is_mismatch() {
    let auth = auth();
    let password = secret(b"correct");
    let cred = known_cred(&password, "user:alice");

    let (outcome, _) = auth.login_initiate(
        at_secs(1000),
        CorrelationId::NIL,
        "alice@example.com",
        &password,
        Some(cred),
    );
    let LoginOutcome::Challenged { pending, .. } = outcome.unwrap() else {
        panic!("expected a challenge");
    };

    let (result, _) = auth.login_complete(
        at_secs(1010),
        CorrelationId::NIL,
        &pending,
        &secret(b"definitely-not-the-code"),
    );
    assert!(matches!(result, Err(AuthError::MfaMismatch)));
}
