//! Domain events — the spine half of the event seam.

/// A domain event an RTM emits during dispatch.
///
/// Each module defines its own event type and implements this marker; the
/// runtime aggregates every module's events into a single runtime-wide
/// `RuntimeEvent` (see [`Config::Event`](crate::config::Config::Event) and
/// [`Config::RuntimeEvent`](crate::config::Config::RuntimeEvent)). The spine
/// fixes only the bound — an event is debuggable and `'static`; its shape and
/// meaning belong to the module.
///
/// `Send`/`Sync` are deliberately **absent**: they are a hosted-tier concern
/// belonging on the runtime's `RuntimeEvent` aggregate (which crosses
/// async/thread boundaries), not on this `no_std` spine marker — an EOS event
/// type need not be `Send`. Tightening this bound later would break consumers,
/// so its minimality is intentional.
pub trait Event: core::fmt::Debug + 'static {}
