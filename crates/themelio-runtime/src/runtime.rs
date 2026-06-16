//! Composition: `Hooks`, `RuntimeBuilder`, and the `Runtime` registry.

use core::future::Future;

use themelio_foundation::config::Config;
use themelio_foundation::error::DispatchError;

use crate::context::Context;
use crate::dispatch::{DispatchAsync, Module};

/// Service-lifecycle hooks every module implements; all default to `Ok(())`, so
/// an empty `impl Hooks for MyModule {}` opts into the defaults and any hook can
/// be overridden. The runtime requires it (the builder runs `on_boot`, the
/// runtime runs `on_idle`/`on_shutdown`).
///
/// The runtime fans these across its module(s): `on_boot` at start, `on_idle`
/// between requests, `on_migrate` from the migration orchestrator, `on_shutdown`
/// during graceful shutdown.
pub trait Hooks: Module {
    /// Once per process start, after the runtime is wired.
    fn on_boot(
        &self,
        cx: &Context<Self::Config>,
    ) -> impl Future<Output = Result<(), DispatchError>> + Send {
        let _ = cx;
        async { Ok(()) }
    }

    /// Periodic, between requests; deadline-bounded (e.g. retention sweeps).
    fn on_idle(
        &self,
        cx: &Context<Self::Config>,
    ) -> impl Future<Output = Result<(), DispatchError>> + Send {
        let _ = cx;
        async { Ok(()) }
    }

    /// Invoked by the migration orchestrator.
    fn on_migrate(
        &self,
        cx: &Context<Self::Config>,
    ) -> impl Future<Output = Result<(), DispatchError>> + Send {
        let _ = cx;
        async { Ok(()) }
    }

    /// Once during graceful shutdown (LIFO across modules).
    fn on_shutdown(
        &self,
        cx: &Context<Self::Config>,
    ) -> impl Future<Output = Result<(), DispatchError>> + Send {
        let _ = cx;
        async { Ok(()) }
    }
}

/// Wires the ports and a module, runs `on_boot`, and produces a [`Runtime`].
///
/// Single-module composition for now; heterogeneous multi-module composition
/// (and a `compose_runtime!` macro) is deferred (ADR 0005).
pub struct RuntimeBuilder<M: Hooks> {
    context: Context<M::Config>,
    module: M,
}

impl<M: Hooks> RuntimeBuilder<M> {
    /// Wire a builder from the module's clock, audit sink, and the module.
    pub fn new(
        clock: <M::Config as Config>::Clock,
        audit: <M::Config as Config>::Audit,
        module: M,
    ) -> Self {
        Self {
            context: Context::new(clock, audit),
            module,
        }
    }

    /// Run `on_boot` and produce the runtime.
    ///
    /// # Errors
    /// Whatever `on_boot` returns.
    pub async fn build(self) -> Result<Runtime<M>, DispatchError> {
        self.module.on_boot(&self.context).await?;
        Ok(Runtime {
            context: self.context,
            module: self.module,
        })
    }
}

/// A composed, booted runtime: it dispatches operations to its module and runs
/// the shutdown hook.
pub struct Runtime<M: Hooks> {
    context: Context<M::Config>,
    module: M,
}

impl<M: Hooks> Runtime<M> {
    /// Dispatch one operation to the module.
    ///
    /// # Errors
    /// [`DispatchError`] from the operation (or a port it uses).
    pub async fn call<Op>(
        &self,
        origin: &<M::Config as Config>::Origin,
        op: Op,
    ) -> Result<<M as DispatchAsync<Op>>::Output, DispatchError>
    where
        M: DispatchAsync<Op>,
    {
        self.module.dispatch(&self.context, origin, op).await
    }

    /// Run the periodic idle hook.
    ///
    /// # Errors
    /// Whatever `on_idle` returns.
    pub async fn idle(&self) -> Result<(), DispatchError> {
        self.module.on_idle(&self.context).await
    }

    /// Run the shutdown hook, consuming the runtime.
    ///
    /// # Errors
    /// Whatever `on_shutdown` returns.
    pub async fn shutdown(self) -> Result<(), DispatchError> {
        self.module.on_shutdown(&self.context).await
    }

    /// Borrow the wired context (e.g. to read time outside a dispatch).
    #[must_use]
    pub fn context(&self) -> &Context<M::Config> {
        &self.context
    }
}
