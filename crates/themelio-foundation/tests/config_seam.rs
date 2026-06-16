//! Seam test: a real module implements `Config` from spine types only.
//!
//! Not a compliance-matrix test — this proves the *mechanism* (the `Config`
//! seam and the `Event`/`Error`/`Origin` it composes) is implementable end to
//! end using nothing but `themelio-foundation`, with no runtime tier in sight.

use core::time::Duration;
use std::fmt;

use themelio_foundation::audit::{AuditEntry, AuditLogger, AuditRecord, Hasher};
use themelio_foundation::config::Config;
use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::error::DispatchError;
use themelio_foundation::event::Event;
use themelio_foundation::origin::{BaseOrigin, OriginSnapshot, OriginTrait, PrincipalId};
use themelio_foundation::time::{
    Clock, MockClock, MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};

// --- a deterministic in-test hasher + in-memory audit sink (spine-only) ---

struct TestHasher;

impl Hasher for TestHasher {
    type Output = [u8; 32];

    fn hash(input: &[u8]) -> [u8; 32] {
        const OFFSETS: [u64; 4] = [
            0xcbf2_9ce4_8422_2325,
            0x8422_2325_cbf2_9ce4,
            0x0100_0000_01b3_0001,
            0xdead_beef_cafe_f00d,
        ];
        const PRIME: u64 = 0x0100_0000_01b3;
        let mut out = [0u8; 32];
        for (lane, &offset) in OFFSETS.iter().enumerate() {
            let mut h = offset;
            for &byte in input {
                h ^= u64::from(byte);
                h = h.wrapping_mul(PRIME);
            }
            let start = lane.wrapping_mul(8);
            let end = start.wrapping_add(8);
            out[start..end].copy_from_slice(&h.to_le_bytes());
        }
        out
    }
}

#[derive(Debug)]
struct AuditUnavailable;

impl fmt::Display for AuditUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("audit sink unavailable")
    }
}

impl std::error::Error for AuditUnavailable {}

#[derive(Default)]
struct MemoryAudit {
    last: Option<AuditEntry<TestHasher>>,
}

impl AuditLogger for MemoryAudit {
    type Hasher = TestHasher;
    type Error = AuditUnavailable;

    fn append(&mut self, record: AuditRecord) -> Result<AuditEntry<TestHasher>, AuditUnavailable> {
        let entry = match &self.last {
            None => AuditEntry::genesis(record),
            Some(previous) => AuditEntry::link(previous, record).map_err(|_| AuditUnavailable)?,
        };
        self.last = Some(entry.clone());
        Ok(entry)
    }
}

// --- a module defined purely against the spine ---

#[derive(Debug, Clone)]
struct Transferred {
    amount: u64,
}

impl Event for Transferred {}

#[derive(Debug)]
enum LedgerEvent {
    Transferred(Transferred),
}

impl From<Transferred> for LedgerEvent {
    fn from(event: Transferred) -> Self {
        LedgerEvent::Transferred(event)
    }
}

#[derive(Debug)]
struct LedgerError {
    reason: &'static str,
}

impl fmt::Display for LedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ledger error: {}", self.reason)
    }
}

impl std::error::Error for LedgerError {}

impl From<LedgerError> for DispatchError {
    fn from(error: LedgerError) -> Self {
        DispatchError::module(Ledger::MODULE, error)
    }
}

struct Ledger;

impl Config for Ledger {
    const MODULE: &'static str = "ledger";
    type RuntimeEvent = LedgerEvent;
    type Event = Transferred;
    type Error = LedgerError;
    type Origin = BaseOrigin<PrincipalId>;
    type Clock = MockClock;
    type Audit = MemoryAudit;
}

// --- the proofs ---

fn assert_is_config<C: Config>() {}

// The headline: a module composes from spine types only. If any associated-type
// bound were unsatisfiable, this would not compile.
#[test]
fn a_module_implements_config_from_spine_types() {
    assert_is_config::<Ledger>();
    assert_eq!(Ledger::MODULE, "ledger");
}

// Config::RuntimeEvent: From<Config::Event> — module events fold into the
// runtime-wide aggregate.
#[test]
fn module_events_fold_into_the_runtime_aggregate() {
    let runtime_event: <Ledger as Config>::RuntimeEvent = Transferred { amount: 100 }.into();
    let LedgerEvent::Transferred(transferred) = runtime_event;
    assert_eq!(transferred.amount, 100);
}

// BaseOrigin carries a correlation id (read generically through OriginTrait) and
// a principal (read concretely).
#[test]
fn origin_carries_correlation_and_principal() {
    let cid = CorrelationId::from_bytes([9u8; 16]);

    let user: BaseOrigin<PrincipalId> = BaseOrigin::User {
        principal: PrincipalId::new("user:alice"),
        correlation_id: cid,
    };
    assert_eq!(user.correlation_id(), cid);
    assert_eq!(
        user.principal().map(PrincipalId::as_str),
        Some("user:alice")
    );

    let system: BaseOrigin<PrincipalId> = BaseOrigin::System {
        correlation_id: cid,
    };
    assert_eq!(OriginTrait::correlation_id(&system), cid);
    assert!(system.principal().is_none());
}

// Config::Error: Into<DispatchError> — a module error composes, tagged with its
// module, and the error source chains.
#[test]
fn module_error_composes_into_dispatch_error() {
    let error: DispatchError = LedgerError {
        reason: "insufficient funds",
    }
    .into();

    match &error {
        DispatchError::Module { module, source } => {
            assert_eq!(*module, "ledger");
            assert!(source.to_string().contains("insufficient funds"));
        }
        other => panic!("expected Module variant, got {other:?}"),
    }
    assert!(error.to_string().contains("module `ledger`"));
    assert!(std::error::Error::source(&error).is_some());
}

#[test]
fn dispatch_error_variants_display_and_chain() {
    assert!(
        DispatchError::Unauthorized
            .to_string()
            .contains("not authorized")
    );
    assert!(
        DispatchError::Invalid {
            message: "bad input".into()
        }
        .to_string()
        .contains("bad input")
    );
    assert!(
        DispatchError::UnknownModule("ghost")
            .to_string()
            .contains("ghost")
    );
    assert!(std::error::Error::source(&DispatchError::Unauthorized).is_none());
}

// The Audit and Clock ports in the seam are real and usable: record evidence
// through the module's configured sink, stamped by its clock.
#[test]
fn the_audit_and_clock_ports_work_through_the_seam() {
    let clock = MockClock::new(TrustedInstant::new(
        WallClock::from_nanos(1_700_000_000_000_000_000),
        MonotonicNanos::from_nanos(0),
        Traceability::Synced {
            source: SyncSource::Ntp,
            max_divergence: Duration::from_micros(50),
        },
    ));
    let mut audit = <Ledger as Config>::Audit::default();

    let record = AuditRecord::new(
        clock.now(),
        OriginSnapshot::Principal(PrincipalId::new("user:alice")),
        CorrelationId::from_bytes([1u8; 16]),
        "transfer",
    );
    let entry = audit.append(record).expect("append through the seam");
    assert_eq!(entry.sequence, 0);
    assert!(
        entry
            .record
            .time
            .traceable_within(Duration::from_micros(100))
    );
}
