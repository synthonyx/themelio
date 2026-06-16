//! Data-subject identity and the erasure trait surface (ADR 0008).

use alloc::string::String;

/// An opaque identifier for a data subject — the person a GDPR Art. 17 erasure
/// request targets. The spine treats it as an opaque token; its meaning (a user
/// id, a hashed identifier) is the consuming product's policy.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DataSubjectId(String);

impl DataSubjectId {
    /// Wrap a subject identifier.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The identifier as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A value that can be erased for GDPR Art. 17 — it knows which subject it
/// belongs to and can scrub itself.
///
/// This is the spine *trait surface* only. The fan-out — indexing by
/// [`DataSubjectId`] and cascading erasure across a real backend — is runtime
/// tier (deferred; see ADR 0008).
pub trait Erasable {
    /// The subject this value's data belongs to.
    fn subject_id(&self) -> &DataSubjectId;

    /// Scrub this value's subject data in place.
    fn erase(&mut self);
}

#[cfg(feature = "serde")]
impl serde::Serialize for DataSubjectId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for DataSubjectId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self(String::deserialize(deserializer)?))
    }
}
