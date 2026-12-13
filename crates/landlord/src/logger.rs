//! Logging: one line per request, tagged with its `x-request-id`. The level
//! comes from `RUST_LOG` (e.g. `debug`, or `info,tower_http=debug`), default `info`.

use std::{io::IsTerminal, time::Duration};

use axum::http::{Request, Response};
use tracing::{Span, field};
use tracing_subscriber::EnvFilter;

/// Call once, first thing in `main`.
pub fn init() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        // Colours only in a terminal, not in files or `docker logs`.
        .with_ansi(std::io::stdout().is_terminal())
        .init();
}

/// The span every log line of a request carries. Only the path is logged,
/// never the query string, which may carry tokens, and a secret in the path
/// is masked.
pub fn request_span<B>(request: &Request<B>) -> Span {
    let request_id = request
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("-");
    let path = loggable_path(request.uri().path());
    tracing::info_span!("REQ", id = request_id, method = %request.method(), path = %path, status = field::Empty)
}

/// Link secrets (a form's share token) can be part of a path. Ids are short
/// (`frm_` + 16); a segment of 24 or more letters and digits is taken for a
/// secret and logged as `…`.
fn loggable_path(path: &str) -> String {
    let secret =
        |segment: &str| segment.len() >= 24 && segment.bytes().all(|b| b.is_ascii_alphanumeric());
    if !path.split('/').any(secret) {
        return path.to_owned();
    }
    path.split('/')
        .map(|segment| if secret(segment) { "…" } else { segment })
        .collect::<Vec<_>>()
        .join("/")
}

/// One line when the response is ready: 5xx as an error, 4xx as a warning.
pub fn log_response<B>(response: &Response<B>, latency: Duration, span: &Span) {
    let status = response.status();
    span.record("status", status.as_u16());
    let latency_ms = format!("{:.1}", latency.as_secs_f64() * 1000.0);
    if status.is_server_error() {
        tracing::error!(latency_ms, "request failed");
    } else if status.is_client_error() {
        tracing::warn!(latency_ms, "request rejected");
    } else {
        tracing::info!(latency_ms, "request done");
    }
}

#[cfg(test)]
mod tests {
    use super::loggable_path;

    #[test]
    fn secrets_in_paths_are_masked() {
        assert_eq!(
            loggable_path("/api/form/shared/caawIuxg5bTPTcE9Pqiz9KJYl4ocAz47/responses"),
            "/api/form/shared/…/responses"
        );
        assert_eq!(
            loggable_path("/api/form/forms/frm_eKbfIXjMy1OcGitM/responses"),
            "/api/form/forms/frm_eKbfIXjMy1OcGitM/responses"
        );
        assert_eq!(loggable_path("/health"), "/health");
    }
}
