use std::net::SocketAddr;

use fightworld_server::config::Config;
use fightworld_server::vaka::{self, TelemetryLayer};
use fightworld_server::{App, build};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::prelude::*;

#[tokio::main]
async fn main() {
    // Before anything else, so a panic anywhere is reported. Dropped at the end of `main`, which
    // ends the Vaka session and sends what is left.
    let vaka_guard = vaka::init();
    // The log as before, plus Vaka: error lines become Vaka errors, the rest breadcrumbs, and
    // telemetry lines analytics events.
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .with(vaka_sdk::tracing_layer::VakaLayer::default())
        .with(TelemetryLayer)
        .with(LevelFilter::INFO)
        .init();
    tracing::info!("vaka={}, release={}", vaka_guard.is_some(), vaka::release());
    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
    let config = Config::from_env();
    let providers: Vec<&str> = config.providers.iter().map(|p| p.id.as_str()).collect();
    tracing::info!(
        "dev_login={}, guest_play={}, world_seed={:?}, database={}, public_url={}, providers={providers:?}, admins={}, \
         pvp={:?}, client_ip_header={:?}, worlds={}, world_capacity={}",
        config.dev_login,
        config.guest_play,
        config.world_seed,
        config.database_url.is_some(),
        config.public_url,
        config.admins.len(),
        config.pvp,
        config.client_ip_header,
        config.worlds,
        config.world_capacity
    );
    if !config.static_dir.join("index.html").is_file() {
        // Without the client every page is a 404, which looks like a broken server.
        let source = if std::env::var_os("STATIC_DIR").is_some() { "STATIC_DIR is set to" } else { "the default is" };
        tracing::error!(
            "no client found: {source} {:?}, which has no index.html (looked in {}). \
             Unset STATIC_DIR to use this repository's client/dist, or build the client with \
             `npm install && npm run build` in client/.",
            config.static_dir,
            std::path::absolute(&config.static_dir).unwrap_or_else(|_| config.static_dir.clone()).display()
        );
        vaka::flush();
        std::process::exit(1);
    }
    let App { router, worlds } = match build(config).await {
        Ok(app) => app,
        Err(error) => {
            tracing::error!("could not start: {error}");
            vaka::flush();
            std::process::exit(1);
        }
    };
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind port");
    tracing::info!("listening on {addr}");
    // Everyone is told, saved and sent off to come back by themselves before the server stops
    // listening; connections that arrive meanwhile are sent off the same way.
    let drained = async move {
        shutdown_signal().await;
        tracing::info!("stopping: saving everyone and asking them to come back shortly");
        worlds.drain().await;
    };
    // The connection's address counts guest sign-ups when no proxy header names the player's.
    axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(drained)
        .await
        .expect("server error");
    tracing::info!("stopped");
    drop(vaka_guard);
}

/// Resolves on Ctrl-C, or on SIGTERM, which is what Docker sends to stop a container.
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut terminate) => {
                tokio::select! {
                    () = ctrl_c => {}
                    _ = terminate.recv() => {}
                }
            }
            Err(error) => {
                tracing::warn!("cannot listen for SIGTERM: {error}");
                ctrl_c.await;
            }
        }
    }
    #[cfg(not(unix))]
    ctrl_c.await;
}
