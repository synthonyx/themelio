//! Themelio HTTP/JSON adapter (ADR 0018).
//!
//! A typed dispatch router that exposes a [`Runtime`] over HTTP. Build it with
//! [`Api::new`], register one route per operation with [`Api::route`], and call
//! [`Api::into_router`] to get an [`axum::Router`] to serve. Per route the
//! adapter owns: JSON body → `Op`, [`Runtime::call`], `Output` → JSON, origin
//! extraction, the W3C `traceparent` edge, and [`DispatchError`] → HTTP status.
//!
//! `axum`/`hyper`/`tower` are owned by this crate (it is the adapter) and never
//! appear in any other crate's API. The module operations exposed over HTTP opt
//! into `serde`; the runtime and spine stay serde-free.
//!
//! Because [`Api::into_router`] returns an [`axum::Router`], this crate's public
//! API tracks `axum`'s version — an `axum` major/minor upgrade is a breaking
//! change here, and a consumer's own `axum` must be compatible with the version
//! this crate links. (The same accepted coupling as `sqlx` in the Postgres
//! backend; ADR 0018.)

#![deny(missing_docs)]

use std::sync::Arc;

use axum::Json;
use axum::Router;
use axum::body::Bytes;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodFilter, on};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use themelio_foundation::config::Config;
use themelio_foundation::correlation::CorrelationId;
use themelio_foundation::error::DispatchError;
use themelio_foundation::origin::{BaseOrigin, PrincipalId};
use themelio_runtime::{DispatchAsync, Hooks, Runtime};
use themelio_tracing::TraceContext;

/// The origin extractor: derives the caller identity for a request, or rejects
/// it with a [`DispatchError`] (e.g. [`DispatchError::Unauthorized`] → 401).
type OriginFn<O> = Arc<dyn Fn(&HeaderMap) -> Result<O, DispatchError> + Send + Sync>;

/// A builder that turns a [`Runtime`] into an [`axum::Router`] by registering
/// one route per operation. See the module docs and ADR 0018.
pub struct Api<M: Hooks> {
    runtime: Arc<Runtime<M>>,
    origin: OriginFn<<M::Config as Config>::Origin>,
    router: Router,
}

impl<M> Api<M>
where
    M: Hooks + 'static,
    // The adapter serves the runtime across threads, so the wired ports must be
    // thread-safe (the `Clock`/`AuditLogger` traits don't require it themselves).
    <M::Config as Config>::Origin: Send + Sync + 'static,
    <M::Config as Config>::Clock: Send + Sync + 'static,
    <M::Config as Config>::Audit: Send + 'static,
{
    /// Start a router for `runtime`, deriving each call's origin via `origin`.
    ///
    /// `origin` maps the request headers to the module's `Config::Origin` (or
    /// rejects with a [`DispatchError`]). For the common anonymous case, pass
    /// `|h| Ok(`[`anonymous_origin`]`(h))`.
    pub fn new<F>(runtime: Arc<Runtime<M>>, origin: F) -> Self
    where
        F: Fn(&HeaderMap) -> Result<<M::Config as Config>::Origin, DispatchError>
            + Send
            + Sync
            + 'static,
    {
        Self {
            runtime,
            origin: Arc::new(origin),
            router: Router::new(),
        }
    }

    /// Register `method path` to dispatch operation `Op`: the JSON request body
    /// is deserialized into `Op`, dispatched, and the `Output` serialized to a
    /// JSON response (errors map to status codes).
    ///
    /// # Panics
    /// At registration (a wiring-time programming error, like axum's own
    /// route-conflict panic) if `method` is not a method axum can route — use a
    /// standard verb (`GET`/`POST`/`PUT`/`DELETE`/`PATCH`/…).
    #[must_use]
    pub fn route<Op>(mut self, method: Method, path: &str) -> Self
    where
        M: DispatchAsync<Op>,
        Op: DeserializeOwned + Send + 'static,
        <M as DispatchAsync<Op>>::Output: Serialize,
    {
        let runtime = Arc::clone(&self.runtime);
        let origin = Arc::clone(&self.origin);
        let handler = move |headers: HeaderMap, body: Bytes| {
            let runtime = Arc::clone(&runtime);
            let origin = Arc::clone(&origin);
            async move { dispatch::<M, Op>(&runtime, &origin, &headers, &body).await }
        };
        // A method axum can't route is a wiring-time programming error — fail
        // loudly at registration rather than silently mis-routing.
        let Ok(filter) = MethodFilter::try_from(method) else {
            panic!(
                "themelio-api-axum: the method passed to `route` is not routable \
                 (use GET/POST/PUT/DELETE/PATCH/HEAD/OPTIONS)"
            );
        };
        self.router = self.router.route(path, on(filter, handler));
        self
    }

    /// Finish the builder and return the [`axum::Router`] to serve.
    pub fn into_router(self) -> Router {
        self.router
    }
}

/// The default origin extractor: an [`BaseOrigin::Anonymous`] whose correlation
/// id is taken from the inbound `traceparent`'s trace id (unifying the W3C trace
/// with the audit correlation), or freshly generated when none is present.
#[must_use]
pub fn anonymous_origin(headers: &HeaderMap) -> BaseOrigin<PrincipalId> {
    let correlation_id =
        inbound_trace(headers).map_or_else(fresh_correlation_id, |trace| trace.trace_id());
    BaseOrigin::Anonymous { correlation_id }
}

/// Parse the inbound W3C `traceparent` header, if present and well-formed.
fn inbound_trace(headers: &HeaderMap) -> Option<TraceContext> {
    headers
        .get(HeaderName::from_static("traceparent"))
        .and_then(|value| value.to_str().ok())
        .and_then(|raw| raw.parse::<TraceContext>().ok())
}

/// A random correlation id (degrades to nil if the OS RNG is unavailable).
fn fresh_correlation_id() -> CorrelationId {
    let mut bytes = [0u8; 16];
    let _ = getrandom::getrandom(&mut bytes);
    CorrelationId::from_bytes(bytes)
}

/// Drive one dispatch: extract origin, deserialize `Op`, call the runtime, and
/// serialize the `Output` (or map the error).
async fn dispatch<M, Op>(
    runtime: &Runtime<M>,
    origin: &OriginFn<<M::Config as Config>::Origin>,
    headers: &HeaderMap,
    body: &[u8],
) -> Response
where
    M: Hooks + DispatchAsync<Op>,
    Op: DeserializeOwned + Send,
    <M as DispatchAsync<Op>>::Output: Serialize,
    <M::Config as Config>::Origin: Send + Sync,
{
    let trace = inbound_trace(headers);
    let who = match origin(headers) {
        Ok(who) => who,
        Err(error) => return error_response(&error),
    };
    let op: Op = match serde_json::from_slice(body) {
        Ok(op) => op,
        Err(error) => {
            return error_response(&DispatchError::Invalid {
                message: error.to_string(),
            });
        }
    };
    match runtime.call(&who, op).await {
        Ok(output) => success_response(&output, trace.as_ref()),
        Err(error) => error_response(&error),
    }
}

/// A 200 JSON response carrying the serialized `output`, echoing `traceparent`.
fn success_response<T: Serialize>(output: &T, trace: Option<&TraceContext>) -> Response {
    let Ok(body) = serde_json::to_vec(output) else {
        return internal_error();
    };
    let mut response = body.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    if let Some(trace) = trace {
        if let Ok(value) = HeaderValue::from_str(&trace.to_string()) {
            response
                .headers_mut()
                .insert(HeaderName::from_static("traceparent"), value);
        }
    }
    response
}

/// Map a [`DispatchError`] to an HTTP status + JSON body. Module errors expose
/// only the failing module's name, never the source (no internal leakage).
fn error_response(error: &DispatchError) -> Response {
    match error {
        DispatchError::Unauthorized => (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "unauthorized" })),
        )
            .into_response(),
        DispatchError::Invalid { message } => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "invalid", "message": message })),
        )
            .into_response(),
        DispatchError::UnknownModule(module) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "unknown_module", "module": module })),
        )
            .into_response(),
        DispatchError::Module { module, .. } => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "module", "module": module })),
        )
            .into_response(),
        _ => internal_error(),
    }
}

/// A generic 500 (serialization failure or an unmodelled error).
fn internal_error() -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "error": "internal" })),
    )
        .into_response()
}
