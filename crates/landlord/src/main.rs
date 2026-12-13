mod config;
mod logger;
mod middle;
mod router;

use anyhow::Context;
use tokio::net::TcpListener;

use crate::config::Config;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    logger::init();

    let configs = Config::new().context("Reading configuration")?;
    let address = configs.server.address();

    let router = router::new().await?;

    let listener = TcpListener::bind(&address)
        .await
        .with_context(|| format!("binding address"))?;

    tracing::info!("listening on http://{address}");

    axum::serve(listener, router)
        .await
        .with_context(|| format!("Creating router"))?;

    Ok(())
}
