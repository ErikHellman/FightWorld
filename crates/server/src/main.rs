use std::net::SocketAddr;
use std::path::PathBuf;

use fightworld_server::{Config, app};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8080);
    let config = Config {
        static_dir: PathBuf::from(std::env::var("STATIC_DIR").unwrap_or_else(|_| "client/dist".into())),
        dev_login: std::env::var("DEV_LOGIN").is_ok_and(|v| v == "true"),
        world_seed: Some(std::env::var("WORLD_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1)),
    };
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind port");
    tracing::info!("listening on {addr}, dev_login={}, world_seed={:?}", config.dev_login, config.world_seed);
    axum::serve(listener, app(&config))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("server error");
}
