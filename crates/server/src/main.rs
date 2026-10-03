use std::net::SocketAddr;

use fightworld_server::app;
use fightworld_server::config::Config;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
    let config = Config::from_env();
    let providers: Vec<&str> = config.providers.iter().map(|p| p.id.as_str()).collect();
    tracing::info!(
        "dev_login={}, world_seed={:?}, database={}, public_url={}, providers={providers:?}",
        config.dev_login,
        config.world_seed,
        config.database_url.is_some(),
        config.public_url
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
        std::process::exit(1);
    }
    let router = match app(config).await {
        Ok(router) => router,
        Err(error) => {
            tracing::error!("could not start: {error}");
            std::process::exit(1);
        }
    };
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind port");
    tracing::info!("listening on {addr}");
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("server error");
}
