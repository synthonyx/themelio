//! Caller attribution (spine tier).
//!
//! Three things live here, all `no_std`: the [`OriginTrait`] abstraction a
//! dispatch carries to know *who* is calling; the standard concrete origin
//! [`BaseOrigin<P>`] (System / Service / User / Anonymous); and the frozen,
//! encodable [`OriginSnapshot`] an audit entry records. What is *not* here is
//! transport-specific **extraction** — mapping Keycloak/LDAP claims onto a
//! `BaseOrigin<P>` is the runtime tier's job (see `docs/consuming-themelio.md`).
//! The principal identifier is opaque to the spine — its meaning (a user id, a
//! service name) is the consuming product's policy.

use alloc::string::String;

use crate::correlation::CorrelationId;

/// An opaque principal identifier. Its interpretation — a user id, a service
/// name, a key fingerprint — is the consuming product's policy; the spine
/// treats it as text and never parses it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PrincipalId(String);

impl PrincipalId {
    /// Wrap a principal identifier.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The identifier as text (the form used for canonical encoding).
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The attribution an audit entry freezes: who an audited action is for.
///
/// A frozen, concrete value so an [`crate::audit::AuditEntry`] is deterministically
/// encodable and hashable — it is not generic over a principal type the way the
/// hosted dispatch origin is.
///
/// `#[non_exhaustive]`: delegated / impersonated / multi-principal attribution
/// are realistic future variants, so consumers must keep a wildcard arm.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum OriginSnapshot {
    /// A system-initiated action with no external principal.
    System,
    /// An action attributed to a principal.
    Principal(PrincipalId),
}

impl OriginSnapshot {
    /// The attributed principal, or `None` for a system action.
    #[must_use]
    pub fn principal(&self) -> Option<&PrincipalId> {
        match self {
            OriginSnapshot::System => None,
            OriginSnapshot::Principal(principal) => Some(principal),
        }
    }
}

/// The caller-identity abstraction a dispatch carries.
///
/// The runtime reads an origin generically through this trait — every call has
/// a [`CorrelationId`] tying its events and audit entries together. Principal
/// access is concrete-type-specific (a module that uses [`BaseOrigin`] reaches
/// its principal directly), so it is deliberately *not* on this trait.
///
/// **Deferred (M3 Phase 2):** a generic origin → [`OriginSnapshot`] method, so
/// dispatch can attribute an audit entry without knowing the concrete origin.
/// Its shape is settled with the dispatch design (ADR 0005) because it also
/// decides how an `Anonymous` origin is represented in the audit trail (today
/// [`OriginSnapshot`] is only `System | Principal`); baking a lossy mapping in
/// here would mis-attribute evidence. Adding it is a sanctioned pre-`1.0`
/// change — see `docs/roadmap.md` M3.
pub trait OriginTrait {
    /// The correlation id tying this call's events and audit evidence together.
    fn correlation_id(&self) -> CorrelationId;
}

/// The standard concrete origin: who initiated a call, plus its correlation id.
///
/// Generic over the principal type `P` so a product maps its own identity model
/// (Keycloak/LDAP claims, a service token) onto it. `#[non_exhaustive]`: further
/// origin kinds (e.g. delegated/impersonated) are realistic, so consumers must
/// keep a wildcard arm when matching.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BaseOrigin<P> {
    /// A system-internal action with no external principal.
    System {
        /// Correlates this call's evidence.
        correlation_id: CorrelationId,
    },
    /// A trusted service principal.
    Service {
        /// The calling service.
        principal: P,
        /// Correlates this call's evidence.
        correlation_id: CorrelationId,
    },
    /// An end-user principal.
    User {
        /// The calling user.
        principal: P,
        /// Correlates this call's evidence.
        correlation_id: CorrelationId,
    },
    /// An unauthenticated caller.
    Anonymous {
        /// Correlates this call's evidence.
        correlation_id: CorrelationId,
    },
}

impl<P> BaseOrigin<P> {
    /// The attributed principal, or `None` for a system or anonymous call.
    #[must_use]
    pub fn principal(&self) -> Option<&P> {
        match self {
            BaseOrigin::Service { principal, .. } | BaseOrigin::User { principal, .. } => {
                Some(principal)
            }
            BaseOrigin::System { .. } | BaseOrigin::Anonymous { .. } => None,
        }
    }
}

impl<P> OriginTrait for BaseOrigin<P> {
    fn correlation_id(&self) -> CorrelationId {
        match self {
            BaseOrigin::System { correlation_id }
            | BaseOrigin::Anonymous { correlation_id }
            | BaseOrigin::Service { correlation_id, .. }
            | BaseOrigin::User { correlation_id, .. } => *correlation_id,
        }
    }
}
