use std::sync::Arc;

use axum::Router;
use axum::routing::get;
use fightworld_game::map::{WORLD_RADIUS, WorldMap};
use tokio::sync::mpsc;
use tower_http::services::{ServeDir, ServeFile};

use crate::config::Config;
use crate::oauth::Provider;
use crate::store::Store;

pub mod api;
pub mod auth;
pub mod config;
pub mod game_loop;
pub mod oauth;
pub mod progress;
pub mod saver;
pub mod secrets;
pub mod store;
pub mod ws;

#[derive(Clone)]
pub struct AppState {
    pub game: mpsc::Sender<game_loop::Command>,
    pub store: Store,
    pub dev_login: bool,
    pub providers: Arc<Vec<Provider>>,
    pub public_url: String,
    /// Cookies get the `Secure` attribute when the site is served over HTTPS.
    pub secure_cookies: bool,
    pub http: reqwest::Client,
}

/// Connects the store, starts the game loop and builds the router.
pub async fn app(config: Config) -> Result<Router, String> {
    let store = match &config.database_url {
        Some(url) => Store::postgres(url).await.map_err(|error| format!("database: {error:?}"))?,
        None => {
            tracing::warn!("DATABASE_URL is not set: accounts and characters live in memory and are lost on restart");
            Store::memory()
        }
    };
    let map = match config.world_seed {
        Some(seed) => WorldMap::generate(seed),
        None => WorldMap::empty(WORLD_RADIUS),
    };
    let http = reqwest::Client::builder().build().map_err(|error| format!("http client: {error}"))?;
    let state = AppState {
        game: game_loop::spawn_game(map, config.world_seed.is_some()),
        store,
        dev_login: config.dev_login,
        providers: Arc::new(config.providers),
        secure_cookies: config.public_url.starts_with("https://"),
        public_url: config.public_url,
        http,
    };
    let index = config.static_dir.join("index.html");
    Ok(Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/ws", get(ws::ws_handler))
        .merge(auth::routes(config.dev_login))
        .merge(api::routes())
        .fallback_service(ServeDir::new(&config.static_dir).fallback(ServeFile::new(index)))
        .with_state(state))
}
