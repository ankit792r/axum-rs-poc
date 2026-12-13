use std::time::Duration;

use axum::{
    Json, Router,
    http::{StatusCode, Uri},
    middleware::from_fn,
    routing::get,
};
use serde_json::{Value, json};
use tower::ServiceBuilder;
use tower_http::{
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    timeout::TimeoutLayer,
    trace::TraceLayer,
};

use crate::{logger, middle::tenant_id::extract_tenant_id};

pub async fn new() -> anyhow::Result<Router> {
    let root_router = Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready));

    let middle = ServiceBuilder::new()
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(logger::request_span)
                .on_request(())
                .on_response(logger::log_response)
                .on_failure(()),
        )
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(30),
        ));

    Ok(root_router
        .fallback(fallback)
        .layer(middle)
        .layer(from_fn(extract_tenant_id)))
}

/// Liveness: The process is up
async fn health() -> Json<Value> {
    Json(json!({"status": "ok"}))
}

/// Readyness: The application ready
async fn ready() -> Json<Value> {
    Json(json!({"infra": "up"}))
}

/// Not found fallback
async fn fallback(_uri: Uri) -> (StatusCode, Json<Value>) {
    (
        StatusCode::NOT_FOUND,
        Json(json!({"error": "Route Not found"})),
    )
}
