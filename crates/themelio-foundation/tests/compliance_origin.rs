//! Compliance proof: caller attribution (origin).
//!
//! Referenced by `docs/compliance.md`:
//!   - GDPR Art. 30  — records of processing: the attributed `OriginSnapshot`
//!     frozen on every `AuditRecord`.
//!   - DORA Art. 17  — every dispatch carries a distinguishable origin *kind*
//!     (the four `BaseOrigin<P>` variants).
//!   - eIDAS Art. 24a — identity binding: `User`/`Service` carry a principal.
//!
//! These exercise existing spine primitives; principal access is deliberately
//! concrete on `BaseOrigin` (not on `OriginTrait`), per `origin.rs` / ADR 0005.

use core::time::Duration;

use themelio_foundation::audit::AuditRecord;
use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::origin::{BaseOrigin, OriginSnapshot, OriginTrait, PrincipalId};
use themelio_foundation::time::{
    MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};

// DORA Art. 17: the four origin kinds are distinguishable; eIDAS Art. 24a:
// `User`/`Service` bind a principal, `System`/`Anonymous` do not.
#[test]
fn base_origin_kinds_and_identity_binding() {
    let cid = CorrelationId::from_bytes([1u8; 16]);
    let system: BaseOrigin<PrincipalId> = BaseOrigin::System {
        correlation_id: cid,
    };
    let service = BaseOrigin::Service {
        principal: PrincipalId::new("svc:billing"),
        correlation_id: cid,
    };
    let user = BaseOrigin::User {
        principal: PrincipalId::new("user:alice"),
        correlation_id: cid,
    };
    let anonymous: BaseOrigin<PrincipalId> = BaseOrigin::Anonymous {
        correlation_id: cid,
    };

    assert_eq!(
        service.principal().map(PrincipalId::as_str),
        Some("svc:billing")
    );
    assert_eq!(
        user.principal().map(PrincipalId::as_str),
        Some("user:alice")
    );
    assert_eq!(system.principal(), None);
    assert_eq!(anonymous.principal(), None);

    // Every kind carries the correlation id (the `OriginTrait` contract).
    for origin in [&system, &service, &user, &anonymous] {
        assert_eq!(origin.correlation_id(), cid);
    }
}

// GDPR Art. 30: the attribution an `AuditRecord` records is a frozen
// `OriginSnapshot` — `System` or an attributed `Principal`.
#[test]
fn origin_snapshot_freezes_attribution() {
    assert_eq!(OriginSnapshot::System.principal(), None);
    let attributed = OriginSnapshot::Principal(PrincipalId::new("user:alice"));
    assert_eq!(
        attributed.principal().map(PrincipalId::as_str),
        Some("user:alice")
    );

    let now = TrustedInstant::new(
        WallClock::from_nanos(1_000),
        MonotonicNanos::from_nanos(10),
        Traceability::Synced {
            source: SyncSource::Ntp,
            max_divergence: Duration::from_micros(50),
        },
    );
    let entry = AuditRecord::new(now, attributed.clone(), CorrelationId::NIL, "create");
    // The record freezes exactly the attribution it was given.
    assert_eq!(entry.origin, attributed);
}
