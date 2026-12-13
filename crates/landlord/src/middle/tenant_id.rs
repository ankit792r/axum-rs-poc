use anyhow::{Context, Error, Ok};
use axum::{extract::Request, http::HeaderMap, middleware::Next, response::Response};

pub const TENANT_HEADER: &str = "x-docsy-workspace";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TenantId(String);

impl TenantId {
    pub fn parse(raw: &str) -> Option<Self> {
        let valid = (1..=64).contains(&raw.len())
            && raw
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        valid.then(|| Self(raw.to_owned()))
    }

    pub fn from_header(header: &HeaderMap) -> Result<Option<Self>, Error> {
        let Some(val) = header.get(TENANT_HEADER) else {
            return Ok(None);
        };

        val.to_str()
            .ok()
            .and_then(Self::parse)
            .map(Some)
            .context("Failed to parse tenannt id")
    }
}

pub async fn extract_tenant_id(mut req: Request, next: Next) -> Response {
    next.run(req).await
}
