use std::path::PathBuf;

use axum::Router;
use axum::routing::get;
use tower_http::services::{ServeDir, ServeFile};

pub struct Config {
    pub static_dir: PathBuf,
    pub dev_login: bool,
    pub world_half_size: f32,
}

pub fn app(config: &Config) -> Router {
    let index = config.static_dir.join("index.html");
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .fallback_service(ServeDir::new(&config.static_dir).fallback(ServeFile::new(index)))
}
