use std::path::PathBuf;

use axum::Router;
use axum::routing::get;
use tokio::sync::mpsc;
use tower_http::services::{ServeDir, ServeFile};

pub mod game_loop;
pub mod ws;

pub struct Config {
    pub static_dir: PathBuf,
    pub dev_login: bool,
    pub world_half_size: f32,
}

#[derive(Clone)]
pub struct AppState {
    pub game: mpsc::Sender<game_loop::Command>,
    pub dev_login: bool,
}

/// Builds the router and starts the game loop. Must be called inside a tokio runtime.
pub fn app(config: &Config) -> Router {
    let state = AppState { game: game_loop::spawn_game(config.world_half_size), dev_login: config.dev_login };
    let index = config.static_dir.join("index.html");
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/ws", get(ws::ws_handler))
        .fallback_service(ServeDir::new(&config.static_dir).fallback(ServeFile::new(index)))
        .with_state(state)
}
