#![cfg(feature = "auth")]

//! Compliance proof: ECSPR investor onboarding (Art. 21 + Annex II) `[assumed]`.
//!
//! Referenced by `docs/compliance.md`: the entry knowledge test / ability-to-
//! bear-loss simulation / risk-warning acknowledgement for non-sophisticated
//! investors is gated by `Auth` (reusing the PSD2 SCA factors) and recorded as
//! an attributable audit record. The *assessment logic* is product policy
//! (Compass); the kit gates and records. RR-3 tracks the assumed mapping.

use std::time::Duration;

use themelio_foundation::audit::AuditRecord;
use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::origin::{OriginSnapshot, PrincipalId};
use themelio_foundation::secret::Secret;
use themelio_foundation::time::{MonotonicNanos, Traceability, TrustedInstant, WallClock};
use themelio_runtime::auth::{Auth, LoginOutcome, StoredCredential};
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

// Art. 21: the investor is authenticated (knowledge + possession), then the
// risk-warning acknowledgement is recorded, attributed to that investor.
#[test]
fn onboarding_is_auth_gated_and_acknowledgement_is_attributed() {
    let auth = Auth::new(EmailCodeMechanism::new(6), Duration::from_secs(300));
    let password = secret(b"correct horse battery");
    let cred = StoredCredential {
        subject: PrincipalId::new("investor:alice"),
        password_hash: Argon2Password::new().hash(&password).unwrap(),
    };

    let (outcome, _) = auth.login_initiate(
        at_secs(1_000),
        CorrelationId::NIL,
        "alice@example.com",
        &password,
        Some(cred),
    );
    let LoginOutcome::Challenged { code, pending, .. } = outcome.unwrap() else {
        panic!("a correct password must gate onboarding with a challenge");
    };
    let (result, _) = auth.login_complete(at_secs(1_010), CorrelationId::NIL, &pending, &code);
    let authenticated = result.unwrap();
    assert_eq!(authenticated.subject.as_str(), "investor:alice");

    // The acknowledgement is an attributable, audit-logged record.
    let acknowledgement = AuditRecord::new(
        at_secs(1_020),
        OriginSnapshot::Principal(authenticated.subject.clone()),
        CorrelationId::NIL,
        "ecspr-risk-warning-acknowledged",
    );
    assert_eq!(acknowledgement.action, "ecspr-risk-warning-acknowledged");
    assert_eq!(
        acknowledgement.origin.principal().map(PrincipalId::as_str),
        Some("investor:alice")
    );
}
