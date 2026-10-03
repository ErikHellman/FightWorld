use std::path::PathBuf;

use axum::Router;
use axum::routing::get;
use fightworld_game::map::{WORLD_RADIUS, WorldMap};
use tokio::sync::mpsc;
use tower_http::services::{ServeDir, ServeFile};

pub mod game_loop;
pub mod ws;

pub struct Config {
    pub static_dir: PathBuf,
    pub dev_login: bool,
    /// Seed for the generated world; `None` gives flat, empty ground (used by tests).
    pub world_seed: Option<u64>,
}

#[derive(Clone)]
pub struct AppState {
    pub game: mpsc::Sender<game_loop::Command>,
    pub dev_login: bool,
}

/// Builds the router and starts the game loop. Must be called inside a tokio runtime.
pub fn app(config: &Config) -> Router {
    let map = match config.world_seed {
        Some(seed) => WorldMap::generate(seed),
        None => WorldMap::empty(WORLD_RADIUS),
    };
    let state = AppState { game: game_loop::spawn_game(map), dev_login: config.dev_login };
    let index = config.static_dir.join("index.html");
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/ws", get(ws::ws_handler))
        .fallback_service(ServeDir::new(&config.static_dir).fallback(ServeFile::new(index)))
        .with_state(state)
}
pub mod secrets;
pub mod store;
