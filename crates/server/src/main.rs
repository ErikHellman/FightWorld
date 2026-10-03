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
        tracing::error!(
            "no client found in {}: every page will be a 404. Build it with `npm install && npm run build` in client/, or set STATIC_DIR",
            config.static_dir.display()
        );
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
