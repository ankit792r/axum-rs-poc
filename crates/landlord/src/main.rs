mod config;
mod logger;
mod router;

use anyhow::Context;
use tokio::net::TcpListener;

use infra::cache;

use crate::config::Config;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    logger::init();

    let configs = Config::new().context("Reading configuration")?;
    let address = configs.server.address();

    let _sc: cache::SharedCache = cache::build(&configs.cache).await?;

    let router = router::new(configs.server).await?;

    let listener = TcpListener::bind(&address)
        .await
        .with_context(|| format!("binding address"))?;

    tracing::info!("listening on http://{address}");

    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

/// Resolves on Ctrl-C, or SIGTERM on Unix (what Docker and Kubernetes send).
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.expect("Ctrl-C handler");
    };
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutting down");
}
