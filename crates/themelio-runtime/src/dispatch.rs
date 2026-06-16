//! The dispatch seam: modules and their async operations.

use core::future::Future;

use themelio_foundation::config::Config;
use themelio_foundation::error::DispatchError;

use crate::context::Context;

/// A runtime module: it declares the [`Config`] it runs against.
///
/// `Send + Sync` so a module is shareable across async tasks. A module
/// implements one [`DispatchAsync`] per operation it serves.
pub trait Module: Send + Sync {
    /// The module's compliance / dependency-injection configuration (ADR 0001).
    type Config: Config;
}

/// One async operation a [`Module`] serves, keyed by the operation type `Op`.
///
/// The dispatch borrows the wired ports via [`Context`] and the caller identity
/// via the module's [`Config::Origin`], and returns a typed
/// [`Output`](DispatchAsync::Output) or a [`DispatchError`]. The returned future
/// is `Send` so it runs on a multi-threaded executor.
pub trait DispatchAsync<Op>: Module {
    /// The operation's success output.
    type Output: Send;

    /// Handle one operation.
    fn dispatch(
        &self,
        cx: &Context<Self::Config>,
        origin: &<Self::Config as Config>::Origin,
        op: Op,
    ) -> impl Future<Output = Result<Self::Output, DispatchError>> + Send;
}
