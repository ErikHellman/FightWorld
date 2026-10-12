use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::routing::get;
use fightworld_game::map::{WORLD_RADIUS, WorldMap};
use fightworld_protocol::LeaderboardEntry;
use tokio::sync::mpsc;
use tower_http::services::{ServeDir, ServeFile};

use crate::config::Config;
use crate::game_loop::GameOptions;
use crate::oauth::Provider;
use crate::store::Store;

pub mod api;
pub mod auth;
pub mod config;
pub mod game_loop;
pub mod guest;
pub mod moderation;
pub mod oauth;
pub mod progress;
pub mod saver;
pub mod secrets;
pub mod store;
pub mod ws;

/// Stored characters the leaderboard starts from: twice what it shows, so that rows which leave
/// it (a re-rolled character) have others to take their place.
const LEADERBOARD_SEED_ROWS: u32 = 40;

#[derive(Clone)]
pub struct AppState {
    pub game: mpsc::Sender<game_loop::Command>,
    pub store: Store,
    pub dev_login: bool,
    pub providers: Arc<Vec<Provider>>,
    /// Accounts that may moderate, as `provider:subject`.
    pub admins: Arc<Vec<String>>,
    pub public_url: String,
    /// Cookies get the `Secure` attribute when the site is served over HTTPS.
    pub secure_cookies: bool,
    pub http: reqwest::Client,
    /// Whether "Play as guest" is offered.
    pub guest_play: bool,
    /// Limits how many guest accounts one address creates.
    pub guest_limiter: Arc<guest::RateLimiter>,
    /// Where a reverse proxy puts the player's address; see `Config::client_ip_header`.
    pub client_ip_header: Option<String>,
}

/// The running server: its routes, and the game loop's command channel.
pub struct App {
    pub router: Router,
    pub game: mpsc::Sender<game_loop::Command>,
}

/// Connects the store, starts the saver and the game loop, and builds the router.
pub async fn build(config: Config) -> Result<App, String> {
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
    let ranked =
        store.top_characters(LEADERBOARD_SEED_ROWS).await.map_err(|error| format!("leaderboard: {error:?}"))?;
    let standings = ranked
        .into_iter()
        .map(|r| {
            let entry = LeaderboardEntry {
                name: r.name,
                class: r.class,
                level: r.level,
                xp: r.xp,
                kills: r.kills,
                online: false,
            };
            (r.account_id, entry)
        })
        .collect();
    let options = GameOptions {
        monsters: config.world_seed.is_some(),
        linger_seconds: config.linger_seconds,
        standings,
        pvp: config.pvp,
    };
    let game = game_loop::spawn_game(map, options, saver::spawn_saver(store.clone()));
    guest::spawn_pruner(store.clone());
    let http = reqwest::Client::builder().build().map_err(|error| format!("http client: {error}"))?;
    let state = AppState {
        game: game.clone(),
        store,
        dev_login: config.dev_login,
        providers: Arc::new(config.providers),
        admins: Arc::new(config.admins),
        secure_cookies: config.public_url.starts_with("https://"),
        public_url: config.public_url,
        http,
        guest_play: config.guest_play,
        guest_limiter: Arc::new(guest::RateLimiter::new(config.guests_per_hour, Duration::from_secs(3600))),
        client_ip_header: config.client_ip_header,
    };
    let index = config.static_dir.join("index.html");
    let router = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/ws", get(ws::ws_handler))
        .merge(auth::routes(config.dev_login, config.guest_play))
        .merge(api::routes())
        .fallback_service(ServeDir::new(&config.static_dir).fallback(ServeFile::new(index)))
        .with_state(state);
    Ok(App { router, game })
}

/// The router alone, for tests.
pub async fn app(config: Config) -> Result<Router, String> {
    Ok(build(config).await?.router)
}
