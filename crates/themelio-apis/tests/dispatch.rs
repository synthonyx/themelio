//! HTTP/JSON dispatch behaviour for the api-axum adapter (ADR 0018), driven
//! in-process via `tower::ServiceExt::oneshot` (no socket).

#![cfg(feature = "axum")]

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use serde::{Deserialize, Serialize};
use themelio_apis::{Api, anonymous_origin};
use themelio_foundation::config::Config;
use themelio_foundation::error::DispatchError;
use themelio_foundation::event::Event;
use themelio_foundation::origin::{BaseOrigin, PrincipalId};
use themelio_foundation::time::{
    Clock, MonotonicNanos, SyncSource, Traceability, TrustedInstant, WallClock,
};
use themelio_runtime::audit::FileAuditLogger;
use themelio_runtime::{Context, DispatchAsync, Hooks, Module, RuntimeBuilder};
use tower::ServiceExt;

// ---- a minimal echo module (the smallest thing the adapter can drive) ----

#[derive(Debug)]
struct EchoEvent;
impl Event for EchoEvent {}

#[derive(Debug)]
struct EchoError;
impl fmt::Display for EchoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("echo failed")
    }
}
impl std::error::Error for EchoError {}
impl From<EchoError> for DispatchError {
    fn from(error: EchoError) -> Self {
        DispatchError::module(EchoConfig::MODULE, error)
    }
}

struct FixedClock;
impl Clock for FixedClock {
    fn now(&self) -> TrustedInstant {
        TrustedInstant::new(
            WallClock::from_nanos(1_700_000_000_000_000_000),
            MonotonicNanos::from_nanos(0),
            Traceability::Synced {
                source: SyncSource::Ntp,
                max_divergence: Duration::from_micros(50),
            },
        )
    }
}

struct EchoConfig;
impl Config for EchoConfig {
    const MODULE: &'static str = "echo";
    type RuntimeEvent = EchoEvent;
    type Event = EchoEvent;
    type Error = EchoError;
    type Origin = BaseOrigin<PrincipalId>;
    type Clock = FixedClock;
    type Audit = FileAuditLogger;
}

struct Echo;
impl Module for Echo {
    type Config = EchoConfig;
}
impl Hooks for Echo {}

#[derive(Serialize, Deserialize)]
struct EchoOp {
    msg: String,
}
impl DispatchAsync<EchoOp> for Echo {
    type Output = String;
    async fn dispatch(
        &self,
        _cx: &Context<EchoConfig>,
        _origin: &BaseOrigin<PrincipalId>,
        op: EchoOp,
    ) -> Result<String, DispatchError> {
        Ok(op.msg)
    }
}

#[derive(Serialize, Deserialize)]
struct FailOp;
impl DispatchAsync<FailOp> for Echo {
    type Output = ();
    async fn dispatch(
        &self,
        _cx: &Context<EchoConfig>,
        _origin: &BaseOrigin<PrincipalId>,
        _op: FailOp,
    ) -> Result<(), DispatchError> {
        Err(EchoError.into())
    }
}

static SEQ: AtomicU64 = AtomicU64::new(0);

async fn router_with<F>(origin: F) -> Router
where
    F: Fn(&axum::http::HeaderMap) -> Result<BaseOrigin<PrincipalId>, DispatchError>
        + Send
        + Sync
        + 'static,
{
    let mut path = std::env::temp_dir();
    path.push(format!(
        "themelio-api-test-{}-{}.log",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let runtime = RuntimeBuilder::new(FixedClock, FileAuditLogger::open(&path).unwrap(), Echo)
        .build()
        .await
        .unwrap();
    Api::new(Arc::new(runtime), origin)
        .route::<EchoOp>(Method::POST, "/echo")
        .route::<FailOp>(Method::POST, "/fail")
        .into_router()
}

async fn router() -> Router {
    router_with(|h| Ok(anonymous_origin(h))).await
}

const TRACEPARENT: &str = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";

#[tokio::test]
async fn valid_request_dispatches_and_echoes_traceparent() {
    let response = router()
        .await
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/echo")
                .header(header::CONTENT_TYPE, "application/json")
                .header("traceparent", TRACEPARENT)
                .body(Body::from(r#"{"msg":"hello"}"#))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    // The inbound trace is propagated back to the caller.
    assert_eq!(response.headers().get("traceparent").unwrap(), TRACEPARENT);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert_eq!(&body[..], br#""hello""#);
}

#[tokio::test]
async fn malformed_json_is_a_400() {
    let response = router()
        .await
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/echo")
                .body(Body::from("not json"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_module_error_is_a_500_naming_the_module() {
    let response = router()
        .await
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/fail")
                .body(Body::from("null"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["module"], "echo");
}

#[tokio::test]
async fn a_rejected_origin_is_a_401() {
    let response = router_with(|_| Err(DispatchError::Unauthorized))
        .await
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/echo")
                .body(Body::from(r#"{"msg":"hi"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}
