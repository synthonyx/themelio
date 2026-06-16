//! Dispatch errors.

use alloc::boxed::Box;
use alloc::string::String;
use core::fmt;

/// The error a dispatch returns.
///
/// A module's own [`Config::Error`](crate::config::Config::Error) composes into
/// this via `Into<DispatchError>` — typically by tagging itself with the
/// module's [`MODULE`](crate::config::Config::MODULE) name through
/// [`DispatchError::module`]. The boxed source is `Send + Sync + 'static` so the
/// error crosses the async/thread boundaries a hosted dispatch runs on.
#[derive(Debug)]
#[non_exhaustive]
pub enum DispatchError {
    /// A module returned a domain error, tagged with the module that produced it.
    Module {
        /// The failing module's `Config::MODULE`.
        module: &'static str,
        /// The module's own error.
        source: Box<dyn core::error::Error + Send + Sync + 'static>,
    },
    /// The caller's origin was not authorized for the call.
    Unauthorized,
    /// The request was malformed or failed validation. A struct variant so a
    /// field (e.g. the offending parameter) can be added later without breaking.
    Invalid {
        /// What was wrong with the request.
        message: String,
    },
    /// No module is registered under the addressed name.
    UnknownModule(&'static str),
}

impl DispatchError {
    /// Wrap a module's error, tagging it with the module name. This is the
    /// usual way a `Config::Error` implements `Into<DispatchError>`.
    #[must_use]
    pub fn module<E>(module: &'static str, source: E) -> Self
    where
        E: core::error::Error + Send + Sync + 'static,
    {
        DispatchError::Module {
            module,
            source: Box::new(source),
        }
    }
}

impl fmt::Display for DispatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DispatchError::Module { module, source } => {
                write!(f, "module `{module}` failed: {source}")
            }
            DispatchError::Unauthorized => f.write_str("origin not authorized for this call"),
            DispatchError::Invalid { message } => write!(f, "invalid request: {message}"),
            DispatchError::UnknownModule(module) => {
                write!(f, "no module registered as `{module}`")
            }
        }
    }
}

impl core::error::Error for DispatchError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            DispatchError::Module { source, .. } => Some(source.as_ref()),
            DispatchError::Unauthorized
            | DispatchError::Invalid { .. }
            | DispatchError::UnknownModule(_) => None,
        }
    }
}
